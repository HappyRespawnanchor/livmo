import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import Photos
import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

@MainActor
extension LivmoStore {
    func handleIncomingURL(_ url: URL) {
        if url.scheme?.lowercased() == "livmo",
           url.host?.lowercased() == "import",
           let components = URLComponents(url: url, resolvingAgainstBaseURL: false),
           let batchID = components.queryItems?.first(where: { $0.name == "batch" })?.value,
           UUID(uuidString: batchID) != nil,
           let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: "group.com.livmo.app") {
            let batchDir = container
                .appendingPathComponent("SharedInbox", isDirectory: true)
                .appendingPathComponent(batchID, isDirectory: true)
            let files = (try? FileManager.default.contentsOfDirectory(
                at: batchDir,
                includingPropertiesForKeys: nil
            ))?.filter { !$0.hasDirectoryPath } ?? []
            guard !files.isEmpty else { return }
            activeTab = .import
            setBanner(L10n.s("已从系统分享导入 \(files.count) 个文件", "Imported \(files.count) shared file(s)"))
            importFileURLs(files, cleanupDir: batchDir)
            return
        }

        if url.isFileURL {
            activeTab = .import
            setBanner(L10n.s("已导入共享文件", "Imported shared file"))
            importFileURLs([url])
        }
    }

    func drainPendingSharedInbox() {
        guard let container = FileManager.default.containerURL(
            forSecurityApplicationGroupIdentifier: "group.com.livmo.app"
        ) else { return }
        let inbox = container.appendingPathComponent("SharedInbox", isDirectory: true)
        guard let batchDirs = try? FileManager.default.contentsOfDirectory(
            at: inbox,
            includingPropertiesForKeys: [.isDirectoryKey],
            options: [.skipsHiddenFiles]
        ) else { return }
        for batchDir in batchDirs where batchDir.hasDirectoryPath {
            guard UUID(uuidString: batchDir.lastPathComponent) != nil else { continue }
            let files = (try? FileManager.default.contentsOfDirectory(
                at: batchDir,
                includingPropertiesForKeys: nil
            ))?.filter { !$0.hasDirectoryPath } ?? []
            if files.isEmpty {
                try? FileManager.default.removeItem(at: batchDir)
                continue
            }
            activeTab = .import
            importFileURLs(files, cleanupDir: batchDir)
        }
    }

    @available(iOS 16.0, *)
    func importPickedPhotoItems(_ items: [PhotosPickerItem]) {
        guard !items.isEmpty else { return }
        Task {
            activeImportCount += 1
            isImporting = true
            defer {
                activeImportCount = max(0, activeImportCount - 1)
                isImporting = activeImportCount > 0
            }
            dismissStatusBanner()
            let batchDir = workRoot.appendingPathComponent("import_\(Int(Date().timeIntervalSince1970 * 1000))", isDirectory: true)
            try? FileManager.default.createDirectory(at: batchDir, withIntermediateDirectories: true)

            var pending: [MediaTaskItem] = []
            var copiedForPairing: [(URL, FfiInspectReport, String?)] = []

            for pickerItem in items {
                // 1) If user allowed gallery access and item is linked to a PHAsset, grab original photo + paired MOV.
                if hasGalleryPermission,
                   let assetId = pickerItem.itemIdentifier,
                   let (imgURL, vidURL) = try? await PhotosGalleryService.exportAssetFiles(localIdentifier: assetId, workingDir: batchDir),
                   let report = try? await Task.detached(priority: .userInitiated, operation: {
                       try inspectFile(path: imgURL.path)
                   }).value
                {
                    if report.kind == .motionPhoto || vidURL != nil {
                        pending.append(
                            MediaTaskItem(
                                id: UUID().uuidString,
                                assetIdentifier: nil,
                                inputURL: imgURL,
                                displayName: imgURL.lastPathComponent,
                                kind: report.kind,
                                imageFormat: report.imageFormat,
                                motionVersion: report.motionVersion,
                                fileSize: report.fileSize,
                                assetId: report.assetId,
                                videoOffset: report.videoOffset,
                                videoLength: report.videoLength,
                                presentationTimestampUs: report.presentationTimestampUs,
                                pairedVideoURL: vidURL,
                                status: .ready
                            )
                        )
                    } else {
                        // Preserve original filename stem so legacy vivo `<stem>.jpg` + `<stem>.mp4`
                        // pairs cleanly via `mergeImportedFiles` without leaking duplicate files.
                        let vivoId = Self.extractVivoLivePhotoId(from: imgURL)
                        copiedForPairing.append((imgURL, report, vivoId))
                    }
                    continue
                }

                // 2) Even WITHOUT gallery permission, PhotosPicker can transfer PHLivePhoto directly (image + paired MOV).
                if let livePhoto = try? await pickerItem.loadTransferable(type: PHLivePhoto.self),
                   let (imgURL, vidURL) = try? await PhotosGalleryService.exportLivePhotoFiles(livePhoto, workingDir: batchDir),
                   let report = try? await Task.detached(priority: .userInitiated, operation: {
                       try inspectFile(path: imgURL.path)
                   }).value,
                   (report.kind == .motionPhoto || vidURL != nil)
                {
                    pending.append(
                        MediaTaskItem(
                            id: UUID().uuidString,
                            assetIdentifier: nil,
                            inputURL: imgURL,
                            displayName: imgURL.lastPathComponent,
                            kind: report.kind,
                            imageFormat: report.imageFormat,
                            motionVersion: report.motionVersion,
                            fileSize: report.fileSize,
                            assetId: report.assetId,
                            videoOffset: report.videoOffset,
                            videoLength: report.videoLength,
                            presentationTimestampUs: report.presentationTimestampUs,
                            pairedVideoURL: vidURL,
                            status: .ready
                        )
                    )
                    continue
                }

                // 2b) If user allowed gallery access and item is a standalone video PHAsset (e.g. legacy vivo .mp4), preserve its original filename.
                if hasGalleryPermission,
                   let assetId = pickerItem.itemIdentifier,
                   let vidURL = try? await PhotosGalleryService.exportVideoFile(localIdentifier: assetId, workingDir: batchDir),
                   let (report, vivoId) = try? await Task.detached(priority: .userInitiated, operation: {
                       let rep = try inspectFile(path: vidURL.path)
                       let vId = Self.extractVivoLivePhotoId(from: vidURL)
                       return (rep, vId)
                   }).value
                {
                    copiedForPairing.append((vidURL, report, vivoId))
                    continue
                }

                guard let data = try? await pickerItem.loadTransferable(type: Data.self) else { continue }
                let fallbackExt = inferPickerExtension(pickerItem)
                let ext = Self.inferMediaExtension(from: data, fallback: fallbackExt)
                let prefix = (ext == "mp4" || ext == "mov") ? "video" : "photo"
                let filename = "\(prefix)_\(UUID().uuidString.prefix(8)).\(ext)"
                let fileURL = batchDir.appendingPathComponent(filename)
                do {
                    let (report, vivoId) = try await Task.detached(priority: .userInitiated) {
                        try data.write(to: fileURL, options: .atomic)
                        let rep = try inspectFile(path: fileURL.path)
                        let vId = Self.extractVivoLivePhotoId(from: fileURL)
                        return (rep, vId)
                    }.value
                    copiedForPairing.append((fileURL, report, vivoId))
                } catch {
                    pending.append(
                        MediaTaskItem(
                            id: UUID().uuidString,
                            assetIdentifier: nil,
                            inputURL: fileURL,
                            displayName: filename,
                            kind: .unknown,
                            imageFormat: nil,
                            motionVersion: nil,
                            fileSize: UInt64(data.count),
                            assetId: nil,
                            videoOffset: nil,
                            videoLength: nil,
                            presentationTimestampUs: nil,
                            pairedVideoURL: nil,
                            status: .failed,
                            message: error.localizedDescription
                        )
                    )
                }
            }

            if !pending.isEmpty {
                importItems.append(contentsOf: pending)
            }
            if !copiedForPairing.isEmpty {
                mergeImportedFiles(copiedForPairing, failedItems: [])
            } else if selectedItemID == nil {
                selectedItemID = importItems.first?.id
            }
        }
    }

    func importFileURLs(_ urls: [URL], cleanupDir: URL? = nil) {
        guard !urls.isEmpty else { return }
        Task {
            activeImportCount += 1
            isImporting = true
            defer {
                activeImportCount = max(0, activeImportCount - 1)
                isImporting = activeImportCount > 0
            }
            dismissStatusBanner()
            let batchDir = workRoot.appendingPathComponent("import_\(Int(Date().timeIntervalSince1970 * 1000))", isDirectory: true)
            try? FileManager.default.createDirectory(at: batchDir, withIntermediateDirectories: true)

            let (copied, failedItems) = await Task.detached(priority: .userInitiated) {
                var copiedOut: [(URL, FfiInspectReport, String?)] = []
                var failedOut: [MediaTaskItem] = []
                for url in urls {
                    let accessed = url.startAccessingSecurityScopedResource()
                    defer { if accessed { url.stopAccessingSecurityScopedResource() } }
                    let dest = Self.uniqueFileURL(in: batchDir, filename: url.lastPathComponent)
                    do {
                        try FileManager.default.copyItem(at: url, to: dest)
                        let report = try inspectFile(path: dest.path)
                        let vivoId = Self.extractVivoLivePhotoId(from: dest)
                        copiedOut.append((dest, report, vivoId))
                    } catch {
                        failedOut.append(
                            MediaTaskItem(
                                id: UUID().uuidString,
                                assetIdentifier: nil,
                                inputURL: dest,
                                displayName: url.lastPathComponent,
                                kind: .unknown,
                                imageFormat: nil,
                                motionVersion: nil,
                                fileSize: 0,
                                assetId: nil,
                                videoOffset: nil,
                                videoLength: nil,
                                presentationTimestampUs: nil,
                                pairedVideoURL: nil,
                                status: .failed,
                                message: error.localizedDescription
                            )
                        )
                    }
                }
                if let cleanupDir {
                    try? FileManager.default.removeItem(at: cleanupDir)
                }
                return (copiedOut, failedOut)
            }.value

            mergeImportedFiles(copied, failedItems: failedItems)
        }
    }

    private func mergeImportedFiles(
        _ copied: [(URL, FfiInspectReport, String?)],
        failedItems: [MediaTaskItem]
    ) {
        func stemOf(_ url: URL) -> String {
            url.deletingPathExtension().lastPathComponent.lowercased()
        }

        func isVivoPair(videoURL: URL?, imgVivoId: String?, vidVivoId: String?) -> Bool {
            if imgVivoId != nil || vidVivoId != nil { return true }
            return videoURL?.pathExtension.lowercased() == "mp4"
        }

        let newVideos = copied.filter { $0.1.kind == .livePhotoVideo || $0.1.kind == .video }
        var pairedVideos = Set<String>()
        var consumedExistingIDs = Set<String>()
        var updatedExisting = importItems
        var pending: [MediaTaskItem] = []

        for (fileURL, report, imgVivoId) in copied {
            switch report.kind {
            case .motionPhoto:
                pending.append(
                    MediaTaskItem(
                        id: UUID().uuidString,
                        assetIdentifier: nil,
                        inputURL: fileURL,
                        displayName: fileURL.lastPathComponent,
                        kind: report.kind,
                        imageFormat: report.imageFormat,
                        motionVersion: report.motionVersion,
                        fileSize: report.fileSize,
                        assetId: report.assetId,
                        videoOffset: report.videoOffset,
                        videoLength: report.videoLength,
                        presentationTimestampUs: report.presentationTimestampUs,
                        pairedVideoURL: nil,
                        status: .ready
                    )
                )
            case .livePhotoImage, .stillImage:
                let imgStem = stemOf(fileURL)
                let imgAssetID = report.assetId

                let batchMatch = newVideos.first(where: { vf, vr, vVivoId in
                    !pairedVideos.contains(vf.path) &&
                        ((imgAssetID != nil && vr.assetId != nil && imgAssetID?.caseInsensitiveCompare(vr.assetId!) == .orderedSame) ||
                            (imgVivoId != nil && vVivoId != nil && imgVivoId == vVivoId) ||
                            stemOf(vf) == imgStem)
                })
                var pairURL: URL? = batchMatch?.0
                var matchedVivo = batchMatch != nil && isVivoPair(videoURL: pairURL, imgVivoId: imgVivoId, vidVivoId: batchMatch?.2)
                if let p = pairURL {
                    pairedVideos.insert(p.path)
                } else if let pairPath = findLivePhotoPair(imagePath: fileURL.path) {
                    let pURL = URL(fileURLWithPath: pairPath)
                    pairURL = pURL
                    pairedVideos.insert(pairPath)
                    matchedVivo = isVivoPair(videoURL: pURL, imgVivoId: imgVivoId, vidVivoId: Self.extractVivoLivePhotoId(from: pURL))
                }

                if pairURL == nil,
                   let existingVid = updatedExisting.first(where: { ex in
                       !consumedExistingIDs.contains(ex.id) &&
                           (ex.kind == .livePhotoVideo || ex.kind == .video) &&
                           ex.inputURL != nil &&
                           ((imgAssetID != nil && ex.assetId != nil && imgAssetID?.caseInsensitiveCompare(ex.assetId!) == .orderedSame) ||
                               (imgVivoId != nil && ex.vivoPairId != nil && imgVivoId == ex.vivoPairId) ||
                               ex.inputURL.map(stemOf) == imgStem)
                   }),
                   let exURL = existingVid.inputURL
                {
                    pairURL = exURL
                    matchedVivo = isVivoPair(videoURL: exURL, imgVivoId: imgVivoId, vidVivoId: existingVid.vivoPairId)
                    consumedExistingIDs.insert(existingVid.id)
                }

                let effectiveMotionVersion = (pairURL != nil && matchedVivo && report.motionVersion == nil)
                    ? "vivo_live"
                    : report.motionVersion

                let msg: String? = pairURL == nil ? (
                    imgVivoId != nil
                        ? L10n.s("旧版 vivo 动态照片，请同时选入对应的 .mp4 视频以自动配对", "Legacy vivo Live Photo — also pick its matching .mp4 video to pair")
                        : (report.kind == .livePhotoImage
                            ? L10n.s("苹果实况照片，请通过“选文件”补充对应的 .mov 视频", "Apple Live Photo — also pick its matching .mov video via Files")
                            : L10n.s("普通静态照片；如为实况/旧版 vivo 动态照片，请补充对应的 .mov / .mp4 视频", "Still photo; for Apple or legacy vivo Live Photos also pick its .mov / .mp4 video"))
                ) : nil
                pending.append(
                    MediaTaskItem(
                        id: UUID().uuidString,
                        assetIdentifier: nil,
                        inputURL: fileURL,
                        displayName: fileURL.lastPathComponent,
                        kind: report.kind,
                        imageFormat: report.imageFormat,
                        motionVersion: effectiveMotionVersion,
                        fileSize: report.fileSize,
                        assetId: report.assetId,
                        videoOffset: report.videoOffset,
                        videoLength: report.videoLength,
                        presentationTimestampUs: report.presentationTimestampUs,
                        pairedVideoURL: pairURL,
                        vivoPairId: imgVivoId,
                        status: pairURL == nil ? .skipped : .ready,
                        message: msg
                    )
                )
            default:
                break
            }
        }

        for (fileURL, report, vidVivoId) in newVideos {
            if pairedVideos.contains(fileURL.path) { continue }
            let vidStem = stemOf(fileURL)
            let vidAssetID = report.assetId
            if let matchIdx = updatedExisting.firstIndex(where: { ex in
                !ex.isMotionPhoto &&
                    ex.pairedVideoURL == nil &&
                    (ex.kind == .livePhotoImage || ex.kind == .stillImage) &&
                    ((vidAssetID != nil && ex.assetId != nil && vidAssetID?.caseInsensitiveCompare(ex.assetId!) == .orderedSame) ||
                        (vidVivoId != nil && ex.vivoPairId != nil && vidVivoId == ex.vivoPairId) ||
                        ex.inputURL.map(stemOf) == vidStem)
            }) {
                let matchedVivo = isVivoPair(videoURL: fileURL, imgVivoId: updatedExisting[matchIdx].vivoPairId, vidVivoId: vidVivoId)
                updatedExisting[matchIdx].pairedVideoURL = fileURL
                if matchedVivo && updatedExisting[matchIdx].motionVersion == nil {
                    updatedExisting[matchIdx].motionVersion = "vivo_live"
                }
                if updatedExisting[matchIdx].vivoPairId == nil {
                    updatedExisting[matchIdx].vivoPairId = vidVivoId
                }
                updatedExisting[matchIdx].status = .ready
                updatedExisting[matchIdx].message = nil
                pairedVideos.insert(fileURL.path)
            } else {
                let msg = vidVivoId != nil
                    ? L10n.s("旧版 vivo 动态视频，请再选入对应的照片文件以自动配对", "Legacy vivo Live video — pick its matching photo to pair automatically")
                    : L10n.s("单独的视频文件，请再选入对应的照片文件以自动配对", "Standalone video — pick its matching photo to pair automatically")
                pending.append(
                    MediaTaskItem(
                        id: UUID().uuidString,
                        assetIdentifier: nil,
                        inputURL: fileURL,
                        displayName: fileURL.lastPathComponent,
                        kind: report.kind,
                        imageFormat: report.imageFormat,
                        motionVersion: report.motionVersion,
                        fileSize: report.fileSize,
                        assetId: report.assetId,
                        videoOffset: report.videoOffset,
                        videoLength: report.videoLength,
                        presentationTimestampUs: report.presentationTimestampUs,
                        pairedVideoURL: nil,
                        vivoPairId: vidVivoId,
                        status: .skipped,
                        message: msg
                    )
                )
            }
        }

        importItems = updatedExisting.filter { !consumedExistingIDs.contains($0.id) } + pending + failedItems
        if selectedItemID == nil { selectedItemID = importItems.first?.id }
    }

    func removeImportItem(_ id: String) {
        importItems.removeAll { $0.id == id }
        if selectedItemID == id { selectedItemID = importItems.first?.id }
    }

    func removeCompletedImports() {
        importItems.removeAll { $0.status == .done || $0.status == .skipped }
        if !importItems.contains(where: { $0.id == selectedItemID }) {
            selectedItemID = importItems.first?.id
        }
        dismissStatusBanner()
    }

    func clearAllImports() {
        importItems.removeAll()
        selectedItemID = nil
        dismissStatusBanner()
    }

    func convertImportQueue() {
        let targets = importItems.filter { $0.isConvertible && $0.status != .done }
        runBatchConvert(targets: targets, isGallery: false)
    }

    func convertSelectedGalleryItems() {
        let targets = galleryItems.filter { $0.selected && $0.isConvertible }
        runBatchConvert(targets: targets, isGallery: true)
    }

    func retryItem(_ id: String, isGallery: Bool) {
        let list = isGallery ? galleryItems : importItems
        guard let target = list.first(where: { $0.id == id && $0.isConvertible }) else { return }
        runBatchConvert(targets: [target], isGallery: isGallery)
    }

    func deleteConvertedOriginals() {
        let ids = lastConvertedOriginalAssetIDs
        guard !ids.isEmpty else { return }
        Task {
            do {
                try await PhotosGalleryService.deleteAssets(localIdentifiers: ids)
                lastConvertedOriginalAssetIDs = []
                setBanner(L10n.s("已清理 \(ids.count) 张原图", "Deleted \(ids.count) original photo(s)"))
                scanGallery()
            } catch {
                let ns = error as NSError
                // User cancelled the system delete confirmation prompt
                if ns.domain == PHPhotosErrorDomain && ns.code == 3072 {
                    return
                }
                setBanner(Self.humanizeError(error), isError: true)
            }
        }
    }

    func retryFailedItems() {
        guard !isProcessing, !lastFailedItemIDs.isEmpty else { return }
        let idSet = Set(lastFailedItemIDs)
        let list = lastFailedIsGallery ? galleryItems : importItems
        let targets = list.filter { idSet.contains($0.id) && $0.isConvertible }
        guard !targets.isEmpty else {
            lastFailedItemIDs = []
            return
        }
        runBatchConvert(targets: targets, isGallery: lastFailedIsGallery)
    }

    func cancelConversion() {
        conversionToken = UUID()
        conversionTask?.cancel()
        conversionTask = nil
        isProcessing = false
        convertDone = 0
        convertTotal = 0
        convertStageText = nil
        for idx in galleryItems.indices where galleryItems[idx].status == .converting {
            galleryItems[idx].status = .ready
        }
        for idx in importItems.indices where importItems[idx].status == .converting {
            importItems[idx].status = .ready
        }
        setBanner(L10n.s("已取消转换", "Conversion cancelled"))
    }

    func refreshCacheSize() {
        let root = workRoot
        Task.detached {
            let workBytes = Self.directorySize(at: root)
            let indexBytes = GalleryIndexStore.shared.cacheFileSizeBytes
            await MainActor.run {
                self.cacheSizeBytes = workBytes + indexBytes
            }
        }
    }

    func clearAppCache() {
        if isProcessing || isScanningGallery || isImporting {
            settingsMessage = L10n.s(
                "请等待当前扫描或转换完成后再清理缓存",
                "Wait for scan or conversion to finish before clearing cache"
            )
            return
        }
        let activePaths = Set(importItems.flatMap { item -> [String] in
            var paths: [String] = []
            if let p = item.inputURL?.path { paths.append(p) }
            if let v = item.pairedVideoURL?.path { paths.append(v) }
            paths.append(contentsOf: item.outputURLs.map(\.path))
            return paths
        })
        let protectedDirs = activeWorkDirNames

        let root = workRoot
        recentGalleryOutputs = []
        Task.detached {
            let fm = FileManager.default
            if let children = try? fm.contentsOfDirectory(at: root, includingPropertiesForKeys: nil) {
                for child in children {
                    if protectedDirs.contains(child.lastPathComponent) {
                        continue
                    }
                    let subpaths = fm.subpaths(atPath: child.path) ?? []
                    let hasActive = subpaths.contains { sub in
                        activePaths.contains(child.appendingPathComponent(sub).path)
                    }
                    if !hasActive && !activePaths.contains(child.path) {
                        try? fm.removeItem(at: child)
                    }
                }
            }
            let remaining = Self.directorySize(at: root) + GalleryIndexStore.shared.cacheFileSizeBytes
            await MainActor.run {
                self.cacheSizeBytes = remaining
                self.settingsMessage = L10n.s("临时缓存已清理", "Temporary cache cleared")
            }
        }
    }

    private func runBatchConvert(targets: [MediaTaskItem], isGallery: Bool) {
        guard !isProcessing, !targets.isEmpty else { return }

        let mode: FfiConvertMode = compatMode ? .compat : .lossless
        let saveToPhotos = autoSaveToGallery
        let tc: FfiTranscoder? = compatMode ? transcoder : nil
        let selectedTargetFormat = targetFormat
        let batchToken = Int(Date().timeIntervalSince1970 * 1000)
        let outRootDir = workRoot.appendingPathComponent("out_\(batchToken)", isDirectory: true)
        let tmpDir = workRoot.appendingPathComponent("convert_tmp_\(batchToken)", isDirectory: true)
        try? FileManager.default.createDirectory(at: outRootDir, withIntermediateDirectories: true)
        try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        activeWorkDirNames.insert(outRootDir.lastPathComponent)
        activeWorkDirNames.insert(tmpDir.lastPathComponent)

        isProcessing = true
        convertDone = 0
        convertTotal = targets.count
        convertStageText = nil
        dismissStatusBanner()
        if isGallery {
            recentGalleryOutputs = []
        }

        let myConversionToken = UUID()
        conversionToken = myConversionToken
        conversionTask = Task { [weak self] in
            guard let self else { return }
            defer {
                try? FileManager.default.removeItem(at: tmpDir)
                self.activeWorkDirNames.remove(tmpDir.lastPathComponent)
                self.activeWorkDirNames.remove(outRootDir.lastPathComponent)
                if self.conversionToken == myConversionToken {
                    isProcessing = false
                    convertDone = 0
                    convertTotal = 0
                    convertStageText = nil
                    conversionTask = nil
                }
            }

            var okCount = 0
            var skipCount = 0
            var failCount = 0
            var failedIds: [String] = []
            var convertedAssetIds: [String] = []
            var cancelled = false
            var batchGalleryOuts: [URL] = []
            transcoder.resetGainMapLossCount()

            enum BatchItemOutcome: Sendable {
                case skipped(id: String, message: String)
                case succeeded(id: String, assetIdentifier: String?, pairedVideoIdentifier: String?, outputs: [URL], message: String)
                case failed(id: String, message: String)
                case cancelled(id: String)
            }

            let maxConcurrent = 2
            var nextIndex = 0

            await withTaskGroup(of: BatchItemOutcome.self) { group in
                @MainActor
                func enqueueNext() {
                    while nextIndex < targets.count {
                        if Task.isCancelled { return }
                        let idx = nextIndex
                        nextIndex += 1
                        let item = targets[idx]

                        let resolvedTarget = Self.resolveTargetFormat(selectedTargetFormat, for: item)

                        if item.alreadyMatchesTarget(resolvedTarget) {
                            skipCount += 1
                            let skipMsg = L10n.s(
                                "已是\(resolvedTarget.shortLabel)，无需重复转换",
                                "Already \(resolvedTarget.shortLabel); skipped"
                            )
                            self.updateItem(id: item.id, isGallery: isGallery) {
                                $0.status = isGallery ? .ready : .skipped
                                $0.selected = false
                                $0.message = skipMsg
                            }
                            self.convertDone = okCount + skipCount + failCount
                            continue
                        }

                        self.updateItem(id: item.id, isGallery: isGallery) {
                            $0.status = .converting
                            $0.message = nil
                        }

                        let itemOutDir = outRootDir.appendingPathComponent("\(idx)", isDirectory: true)
                        let itemTmpDir = tmpDir.appendingPathComponent("\(idx)", isDirectory: true)
                        let reportProgress: @Sendable (Double) -> Void = { [weak self] progress in
                            let store = self
                            Task { @MainActor in
                                let pct = Int((min(max(progress, 0), 1) * 100).rounded())
                                store?.convertStageText = L10n.s(
                                    "正在从 iCloud 下载… \(pct)%",
                                    "Downloading from iCloud… \(pct)%"
                                )
                            }
                        }
                        group.addTask {
                            do {
                                try FileManager.default.createDirectory(at: itemOutDir, withIntermediateDirectories: true)
                                try FileManager.default.createDirectory(at: itemTmpDir, withIntermediateDirectories: true)
                                let (outs, msg) = try await Self.executeSingleConversion(
                                    item: item,
                                    resolvedTarget: resolvedTarget,
                                    itemOutDir: itemOutDir,
                                    itemTmpDir: itemTmpDir,
                                    mode: mode,
                                    transcoder: tc,
                                    saveToPhotos: saveToPhotos,
                                    onDownloadProgress: reportProgress
                                )
                                return .succeeded(id: item.id, assetIdentifier: item.assetIdentifier, pairedVideoIdentifier: item.pairedVideoIdentifier, outputs: outs, message: msg)
                            } catch is CancellationError {
                                return .cancelled(id: item.id)
                            } catch {
                                return .failed(id: item.id, message: Self.humanizeError(error))
                            }
                        }
                        return
                    }
                }

                for _ in 0..<maxConcurrent {
                    enqueueNext()
                }

                for await outcome in group {
                    guard self.conversionToken == myConversionToken else {
                        cancelled = true
                        group.cancelAll()
                        break
                    }
                    self.convertStageText = nil
                    switch outcome {
                    case .skipped:
                        break
                    case .succeeded(let id, let assetID, let pairedAssetID, let outs, let msg):
                        okCount += 1
                        if isGallery {
                            batchGalleryOuts.append(contentsOf: outs)
                            if saveToPhotos {
                                if let assetID { convertedAssetIds.append(assetID) }
                                if let pairedAssetID { convertedAssetIds.append(pairedAssetID) }
                            }
                        }
                        self.updateItem(id: id, isGallery: isGallery) {
                            $0.status = .done
                            $0.selected = false
                            $0.outputURLs = outs
                            $0.message = msg
                        }
                    case .failed(let id, let readable):
                        failCount += 1
                        failedIds.append(id)
                        self.updateItem(id: id, isGallery: isGallery) {
                            $0.status = .failed
                            $0.message = readable
                        }
                    case .cancelled(let id):
                        cancelled = true
                        self.updateItem(id: id, isGallery: isGallery) {
                            $0.status = .ready
                        }
                    }
                    self.convertDone = okCount + skipCount + failCount
                    if !Task.isCancelled && !cancelled {
                        enqueueNext()
                    } else {
                        group.cancelAll()
                    }
                }
            }

            if Task.isCancelled || self.conversionToken != myConversionToken {
                cancelled = true
            }

            if !cancelled && self.conversionToken == myConversionToken {
                if isGallery {
                    recentGalleryOutputs = batchGalleryOuts
                }
                lastFailedItemIDs = failedIds
                lastFailedIsGallery = isGallery
                lastConvertedOriginalAssetIDs = convertedAssetIds
                var summaryZh = "转换完成：成功 \(okCount) 张"
                var summaryEn = "Finished: \(okCount) succeeded"
                if skipCount > 0 {
                    summaryZh += "，跳过同格式 \(skipCount) 张"
                    summaryEn += ", \(skipCount) skipped"
                }
                if failCount > 0 {
                    summaryZh += "，失败 \(failCount) 张（点条目查看详情）"
                    summaryEn += ", \(failCount) failed (tap item for details)"
                }
                let hdrLostCount = transcoder.consumeGainMapLossCount()
                if hdrLostCount > 0 {
                    summaryZh += "；\(hdrLostCount) 张照片的 HDR 高动态光影效果因当前 iOS 版本低于 18，转换后已退回普通亮度"
                    summaryEn += "; \(hdrLostCount) photo(s) fell back to standard brightness because HDR preservation requires iOS 18+"
                }
                setBanner(L10n.s(summaryZh, summaryEn), isError: failCount > 0)

                if saveToPhotos && okCount > 0 && hasGalleryPermission {
                    scanGallery()
                }
            }
        }
    }

    nonisolated private static func executeSingleConversion(
        item: MediaTaskItem,
        resolvedTarget: TargetFormat,
        itemOutDir: URL,
        itemTmpDir: URL,
        mode: FfiConvertMode,
        transcoder: FfiTranscoder?,
        saveToPhotos: Bool,
        onDownloadProgress: @escaping @Sendable (Double) -> Void
    ) async throws -> ([URL], String) {
        let resolvedInputURL: URL
        let resolvedVideoURL: URL?

        if let localURL = item.inputURL {
            resolvedInputURL = localURL
            resolvedVideoURL = item.pairedVideoURL
        } else if let assetID = item.assetIdentifier {
            let (img, vid) = try await PhotosGalleryService.exportAssetFiles(
                localIdentifier: assetID,
                workingDir: itemTmpDir,
                onProgress: onDownloadProgress
            )
            resolvedInputURL = img
            if let vid {
                resolvedVideoURL = vid
            } else if let pairedID = item.pairedVideoIdentifier {
                resolvedVideoURL = try await PhotosGalleryService.exportVideoFile(
                    localIdentifier: pairedID,
                    workingDir: itemTmpDir,
                    onProgress: onDownloadProgress
                )
            } else {
                resolvedVideoURL = nil
            }
        } else {
            throw FfiError.Message(message: L10n.s("缺少源文件", "Missing input source"))
        }

        let outs: [URL]
        let msg: String

        switch resolvedTarget {
        case .livePhoto:
            let res: FfiLivePhotoOutput
            if let pairedVid = resolvedVideoURL {
                let pair = try buildLivePhotoPairNatively(
                    imageURL: resolvedInputURL,
                    videoURL: pairedVid,
                    outDir: itemOutDir,
                    stillImageTimeUs: item.presentationTimestampUs ?? 0,
                    compatMode: mode == .compat
                )
                res = FfiLivePhotoOutput(
                    imagePath: pair.imageURL.path,
                    videoPath: pair.videoURL.path,
                    assetId: pair.assetId
                )
            } else {
                res = try convertMotionToLive(
                    inputPath: resolvedInputURL.path,
                    outputDir: itemOutDir.path,
                    overwrite: true,
                    assetId: nil,
                    mode: mode,
                    transcoder: transcoder
                )
            }
            let imgOut = URL(fileURLWithPath: res.imagePath)
            let vidOut = URL(fileURLWithPath: res.videoPath)
            outs = [imgOut, vidOut]
            if saveToPhotos {
                try await PhotosGalleryService.saveLivePhotoToLibrary(
                    imageURL: imgOut,
                    videoURL: vidOut,
                    assetId: res.assetId,
                    stillImageTimeUs: item.presentationTimestampUs ?? 0
                )
            }
            msg = L10n.s("已转为苹果实况照片", "Converted to Apple Live Photo")
        case .motionPhoto:
            let res = try convertLiveToMotion(
                imagePath: resolvedInputURL.path,
                videoPath: resolvedVideoURL?.path,
                outputDir: itemOutDir.path,
                overwrite: true,
                mode: mode,
                transcoder: transcoder
            )
            let motionOut = URL(fileURLWithPath: res.outputPath)
            outs = [motionOut]
            if saveToPhotos {
                try await PhotosGalleryService.saveMotionPhotoToLibrary(imageURL: motionOut)
            }
            msg = L10n.s("已转为谷歌动态照片", "Converted to Google Motion Photo")
        case .huaweiLive:
            let res = try convertToHuaweiLive(
                imagePath: resolvedInputURL.path,
                videoPath: resolvedVideoURL?.path,
                outputDir: itemOutDir.path,
                overwrite: true,
                mode: mode,
                transcoder: transcoder
            )
            let huaweiOut = URL(fileURLWithPath: res.outputPath)
            outs = [huaweiOut]
            if saveToPhotos {
                try await PhotosGalleryService.saveMotionPhotoToLibrary(imageURL: huaweiOut)
            }
            msg = L10n.s("已转为华为动态照片", "Converted to Huawei Dynamic Photo")
        case .vivoLive:
            let res = try convertToVivoLive(
                imagePath: resolvedInputURL.path,
                videoPath: resolvedVideoURL?.path,
                outputDir: itemOutDir.path,
                overwrite: true,
                mode: mode,
                transcoder: transcoder
            )
            let vivoOut = URL(fileURLWithPath: res.outputPath)
            outs = [vivoOut]
            if saveToPhotos {
                try await PhotosGalleryService.saveMotionPhotoToLibrary(imageURL: vivoOut)
            }
            msg = L10n.s("已转为新版 vivo 动态照片", "Converted to vivo Live (New)")
        case .auto:
            fatalError("Unreachable")
        }

        return (outs, msg)
    }

    nonisolated static func humanizeError(_ error: Error) -> String {
        if let ffiErr = error as? FfiError {
            switch ffiErr {
            case .Message(let msg):
                if msg.contains("HEIC still images require HEIC->JPEG transcoding") {
                    return L10n.s(
                        "该照片为 HEIC 格式，转为安卓动态照片需开启底部「兼容模式」（仅图片转 JPEG，视频流仍无损直拷）",
                        "HEIC image requires \"Compat\" mode below (converts HEIC to JPEG while copying video bit-exact)"
                    )
                }
                return msg
            }
        }
        let ns = error as NSError
        if ns.domain == PHPhotosErrorDomain {
            switch ns.code {
            case 3311:
                return L10n.s(
                    "无照片写入权限，请在系统设置中将照片权限改为“完全访问” (3311)",
                    "Photos write permission denied — enable Full Access in Settings (3311)"
                )
            case 3164:
                return L10n.s(
                    "无法从 iCloud 下载原图，请检查网络或在系统相册中先加载原图 (3164)",
                    "Unable to download original asset from iCloud — check network (3164)"
                )
            case 3302:
                return L10n.s(
                    "系统相册拒绝了该资源，建议开启“兼容模式”并确保照片权限为“完全访问” (3302)",
                    "Photos rejected resource — enable Compatibility Mode & Full Photos Access (3302)"
                )
            default:
                break
            }
        }
        return error.localizedDescription
    }


    nonisolated static func extractVivoLivePhotoId(from url: URL) -> String? {
        guard let handle = try? FileHandle(forReadingFrom: url) else { return nil }
        defer { try? handle.close() }
        let fileSize = (try? handle.seekToEnd()) ?? 0
        guard fileSize > 0 else { return nil }
        let tailLen = min(fileSize, 4096)
        try? handle.seek(toOffset: fileSize - tailLen)
        guard let data = try? handle.read(upToCount: Int(tailLen)), !data.isEmpty else { return nil }
        return extractVivoLivePhotoId(from: data)
    }

    nonisolated static func extractVivoLivePhotoId(from data: Data) -> String? {
        guard let text = String(data: data, encoding: .isoLatin1),
              let keyRange = text.range(of: "\"com.android.camera.livephoto\"") else {
            return nil
        }
        let afterKey = text[keyRange.upperBound...]
        guard let colonIdx = afterKey.firstIndex(of: ":") else { return nil }
        let afterColon = afterKey[afterKey.index(after: colonIdx)...].drop(while: { $0 == " " || $0 == "\t" })
        guard afterColon.first == "\"" else { return nil }
        let valueStart = afterColon.index(after: afterColon.startIndex)
        guard let valueEnd = afterColon[valueStart...].firstIndex(of: "\"") else { return nil }
        let id = String(afterColon[valueStart..<valueEnd]).trimmingCharacters(in: .whitespacesAndNewlines)
        guard !id.isEmpty, !id.hasPrefix("motionphoto") else { return nil }
        return id
    }

    @available(iOS 16.0, *)
    nonisolated private static func inferMediaExtension(from data: Data, fallback: String) -> String {
        if data.count >= 2, data[data.startIndex] == 0xFF, data[data.startIndex + 1] == 0xD8 {
            return "jpg"
        }
        if data.count >= 12,
           let ftyp = String(data: data.subdata(in: 4..<8), encoding: .ascii),
           ftyp == "ftyp",
           let brand = String(data: data.subdata(in: 8..<12), encoding: .ascii)?.lowercased() {
            if ["heic", "heix", "mif1", "msf1", "hevc"].contains(brand) {
                return "heic"
            }
            if brand.hasPrefix("qt") {
                return "mov"
            }
            return "mp4"
        }
        return fallback
    }

    @available(iOS 16.0, *)
    private func inferPickerExtension(_ item: PhotosPickerItem) -> String {
        if item.supportedContentTypes.contains(where: { $0.conforms(to: .quickTimeMovie) }) {
            return "mov"
        }
        if item.supportedContentTypes.contains(where: { $0.conforms(to: .movie) || $0.conforms(to: .mpeg4Movie) }) {
            return "mp4"
        }
        if item.supportedContentTypes.contains(.heic) || item.supportedContentTypes.contains(.heif) {
            return "heic"
        }
        return "jpg"
    }

    nonisolated private static func uniqueFileURL(in dir: URL, filename: String) -> URL {
        var dest = dir.appendingPathComponent(filename)
        if FileManager.default.fileExists(atPath: dest.path) {
            let stem = dest.deletingPathExtension().lastPathComponent
            let ext = dest.pathExtension
            let suffix = String(UUID().uuidString.prefix(5))
            dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem)_\(suffix)" : "\(stem)_\(suffix).\(ext)")
        }
        return dest
    }

}
