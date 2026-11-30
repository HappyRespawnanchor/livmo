import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import Photos
import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

enum AppTab: String, CaseIterable, Identifiable {
    case `import`
    case gallery
    var id: String { rawValue }
}

enum GalleryFilter: String, CaseIterable, Identifiable {
    case all
    case motionOnly
    case liveOnly
    var id: String { rawValue }
}

enum ThemeMode: String, CaseIterable, Identifiable {
    case system
    case light
    case dark
    var id: String { rawValue }
}

enum ConversionStatus: Equatable {
    case ready
    case converting
    case done
    case failed
    case skipped
}

enum TargetFormat: String, CaseIterable, Identifiable {
    case auto
    case livePhoto
    case motionPhoto
    case huaweiLive
    var id: String { rawValue }
}

struct MediaTaskItem: Identifiable, Equatable {
    let id: String
    let assetIdentifier: String?
    let inputURL: URL?
    let displayName: String
    let kind: FfiMediaKind
    let imageFormat: String?
    var motionVersion: String? = nil
    let fileSize: UInt64
    let assetId: String?
    let videoLength: UInt64?
    let presentationTimestampUs: Int64?
    let pairedVideoURL: URL?
    var status: ConversionStatus = .ready
    var outputURLs: [URL] = []
    var message: String? = nil
    var selected: Bool = false

    var isMotionPhoto: Bool {
        kind == .motionPhoto
    }

    var isHuaweiLive: Bool {
        kind == .motionPhoto && motionVersion == "huawei_live"
    }

    var isLivePhoto: Bool {
        (kind == .livePhotoImage || kind == .stillImage) && (pairedVideoURL != nil || assetIdentifier != nil)
    }

    var isConvertible: Bool {
        isMotionPhoto || isLivePhoto
    }

    static func == (lhs: MediaTaskItem, rhs: MediaTaskItem) -> Bool {
        lhs.id == rhs.id &&
            lhs.status == rhs.status &&
            lhs.selected == rhs.selected &&
            lhs.outputURLs == rhs.outputURLs &&
            lhs.message == rhs.message &&
            lhs.pairedVideoURL == rhs.pairedVideoURL
    }
}

@MainActor
final class LivmoStore: ObservableObject {

    @AppStorage("compatMode") var compatMode: Bool = true
    @AppStorage("autoSaveToGallery") var autoSaveToGallery: Bool = true
    @AppStorage("targetFormat") var targetFormatRaw: String = TargetFormat.auto.rawValue
    @AppStorage("themeMode") var themeModeRaw: String = ThemeMode.system.rawValue
    @AppStorage("appLanguage") var appLanguageRaw: String = AppLanguage.system.rawValue

    var targetFormat: TargetFormat {
        get { TargetFormat(rawValue: targetFormatRaw) ?? .auto }
        set {
            targetFormatRaw = newValue.rawValue
            objectWillChange.send()
        }
    }

    @Published var activeTab: AppTab = .import
    @Published var galleryFilter: GalleryFilter = .all
    @Published var hasGalleryPermission: Bool = false
    @Published var isLimitedGalleryAccess: Bool = false
    @Published var isGalleryPermissionDenied: Bool = false
    @Published var isScanningGallery: Bool = false
    @Published var isRefreshingGallery: Bool = false
    @Published var scanProgressText: String? = nil
    @Published var galleryItems: [MediaTaskItem] = []
    @Published var importItems: [MediaTaskItem] = []
    @Published var selectedItemID: String? = nil
    @Published var isProcessing: Bool = false
    @Published var convertDone: Int = 0
    @Published var convertTotal: Int = 0
    @Published var statusBanner: String? = nil
    @Published var settingsMessage: String? = nil
    @Published var cacheSizeBytes: Int64 = 0

    private let transcoder = AppleMediaTranscoder()
    private var scanTask: Task<Void, Never>? = nil
    private var conversionTask: Task<Void, Never>? = nil
    private var photoObserver: PhotoLibraryObserver? = nil

    private lazy var workRoot: URL = {
        let base = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        let dir = base.appendingPathComponent("livmo_work", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }()

    var themeMode: ThemeMode {
        get { ThemeMode(rawValue: themeModeRaw) ?? .system }
        set {
            themeModeRaw = newValue.rawValue
            objectWillChange.send()
        }
    }

    var appLanguage: AppLanguage {
        get { AppLanguage(rawValue: appLanguageRaw) ?? .system }
        set {
            appLanguageRaw = newValue.rawValue
            objectWillChange.send()
        }
    }

    var appLocale: Locale {
        switch appLanguage {
        case .system: return .autoupdatingCurrent
        case .zh: return Locale(identifier: "zh-Hans")
        case .en: return Locale(identifier: "en")
        }
    }

    var preferredColorScheme: ColorScheme? {
        switch themeMode {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }

    var currentList: [MediaTaskItem] {
        switch activeTab {
        case .import:
            return importItems
        case .gallery:
            switch galleryFilter {
            case .all: return galleryItems
            case .motionOnly: return galleryItems.filter { $0.isMotionPhoto }
            case .liveOnly: return galleryItems.filter { $0.isLivePhoto }
            }
        }
    }

    var selectedItem: MediaTaskItem? {
        currentList.first(where: { $0.id == selectedItemID }) ?? currentList.first
    }

    init() {
        updateGalleryAuthorizationState()
        cleanupStaleWorkDirs()
        if hasGalleryPermission {
            ensurePhotoObserverRegistered()
            scanGallery()
        }
    }

    private func ensurePhotoObserverRegistered() {
        guard photoObserver == nil else { return }
        let observer = PhotoLibraryObserver { [weak self] in
            guard let self else { return }
            self.updateGalleryAuthorizationState()
            if self.hasGalleryPermission && self.scanTask == nil && !self.isProcessing {
                self.scanGallery()
            }
        }
        photoObserver = observer
        PHPhotoLibrary.shared().register(observer)
    }

    deinit {
        if let observer = photoObserver {
            PHPhotoLibrary.shared().unregisterChangeObserver(observer)
        }
    }

    private func updateGalleryAuthorizationState() {
        let status = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        hasGalleryPermission = (status == .authorized || status == .limited)
        isLimitedGalleryAccess = (status == .limited)
        isGalleryPermissionDenied = (status == .denied || status == .restricted)
    }

    func refreshGalleryPermissionOnForeground() {
        let wasGranted = hasGalleryPermission
        updateGalleryAuthorizationState()
        if hasGalleryPermission && (!wasGranted || galleryItems.isEmpty) {
            ensurePhotoObserverRegistered()
            scanGallery()
        }
    }

    func requestGalleryAccessAndScan() {
        let current = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        if current == .denied || current == .restricted {
            openSystemSettings()
            return
        }
        Task {
            let status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
            let granted = (status == .authorized || status == .limited)
            hasGalleryPermission = granted
            isLimitedGalleryAccess = (status == .limited)
            isGalleryPermissionDenied = (status == .denied || status == .restricted)
            if granted {
                ensurePhotoObserverRegistered()
                scanGallery()
            }
        }
    }

    func openSystemSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }

    func presentLimitedLibraryPicker() {
        guard let scene = UIApplication.shared.connectedScenes
            .compactMap({ $0 as? UIWindowScene })
            .first(where: { $0.activationState == .foregroundActive }),
              let rootVC = scene.windows.first(where: { $0.isKeyWindow })?.rootViewController
        else { return }
        var topVC = rootVC
        while let presented = topVC.presentedViewController {
            topVC = presented
        }
        PHPhotoLibrary.shared().presentLimitedLibraryPicker(from: topVC)
    }

    func refreshGallery() async {
        scanGallery(isUserRefresh: true)
        if let task = scanTask {
            await task.value
        }
    }

    func scanGallery(isUserRefresh: Bool = false) {
        updateGalleryAuthorizationState()
        guard hasGalleryPermission else { return }
        if scanTask != nil {
            if isUserRefresh { isRefreshingGallery = true }
            return
        }

        isScanningGallery = true
        if isUserRefresh {
            isRefreshingGallery = true
        }
        scanProgressText = L10n.galleryScanning

        scanTask = Task { [weak self] in
            guard let self else { return }
            defer {
                self.isScanningGallery = false
                self.isRefreshingGallery = false
                self.scanProgressText = nil
                self.scanTask = nil
            }
            do {
                let results = try await PhotosGalleryService.scanIncremental(
                    onProgress: { [weak self] done, total, found in
                        Task { @MainActor in
                            self?.scanProgressText = L10n.s(
                                "正在增量扫描 \(done) / \(total) 张 · 共 \(found) 张动态照片",
                                "Scanning \(done) / \(total) · \(found) found"
                            )
                        }
                    },
                    onPartialResults: { [weak self] partial in
                        Task { @MainActor in
                            self?.applyGalleryScanResults(partial)
                        }
                    }
                )
                self.applyGalleryScanResults(results)
            } catch is CancellationError {
                // Deliberately cancelled by user rebuild
            } catch {
                self.statusBanner = error.localizedDescription
            }
        }
    }

    func forceFullGalleryRescan() {
        scanTask?.cancel()
        scanTask = nil
        isScanningGallery = false
        GalleryIndexStore.shared.clear()
        galleryItems = []
        activeTab = .gallery
        settingsMessage = L10n.s("已重建索引，正在后台全量扫描…", "Index cleared; full rescan started…")
        scanGallery()
    }

    func toggleGallerySelection(_ id: String) {
        guard let idx = galleryItems.firstIndex(where: { $0.id == id }) else { return }
        galleryItems[idx].selected.toggle()
        selectedItemID = id
    }

    func setGalleryItemSelected(_ id: String, selected: Bool) {
        guard let idx = galleryItems.firstIndex(where: { $0.id == id }),
              galleryItems[idx].isConvertible,
              galleryItems[idx].selected != selected else { return }
        galleryItems[idx].selected = selected
    }

    func toggleSelectAllCurrentGallery() {
        let visibleIDs = Set(
            currentList
                .filter { $0.isConvertible && $0.status != .done }
                .map(\.id)
        )
        guard !visibleIDs.isEmpty else { return }
        let allSelected = galleryItems
            .filter { visibleIDs.contains($0.id) }
            .allSatisfy(\.selected)
        let target = !allSelected
        for idx in galleryItems.indices where visibleIDs.contains(galleryItems[idx].id) {
            galleryItems[idx].selected = target
        }
    }

    func handleIncomingURL(_ url: URL) {
        if url.scheme?.lowercased() == "livmo",
           url.host?.lowercased() == "import",
           let components = URLComponents(url: url, resolvingAgainstBaseURL: false),
           let batchID = components.queryItems?.first(where: { $0.name == "batch" })?.value,
           !batchID.isEmpty,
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
            statusBanner = L10n.s("已从系统分享导入 \(files.count) 个文件", "Imported \(files.count) shared file(s)")
            importFileURLs(files)
            Task.detached(priority: .utility) {
                try? await Task.sleep(nanoseconds: 5_000_000_000)
                try? FileManager.default.removeItem(at: batchDir)
            }
            return
        }

        if url.isFileURL {
            activeTab = .import
            statusBanner = L10n.s("已导入共享文件", "Imported shared file")
            importFileURLs([url])
        }
    }

    @available(iOS 16.0, *)
    func importPickedPhotoItems(_ items: [PhotosPickerItem]) {
        guard !items.isEmpty else { return }
        Task {
            isProcessing = true
            statusBanner = nil
            let batchDir = workRoot.appendingPathComponent("import_\(Int(Date().timeIntervalSince1970 * 1000))", isDirectory: true)
            try? FileManager.default.createDirectory(at: batchDir, withIntermediateDirectories: true)

            var pending: [MediaTaskItem] = []

            for pickerItem in items {
                // 1) If user allowed gallery access and item is linked to a PHAsset, grab original photo + paired MOV.
                if hasGalleryPermission,
                   let assetId = pickerItem.itemIdentifier,
                   let (imgURL, vidURL) = try? await PhotosGalleryService.exportAssetFiles(localIdentifier: assetId, workingDir: batchDir),
                   let report = try? inspectFile(path: imgURL.path),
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
                            fileSize: report.fileSize,
                            assetId: report.assetId,
                            videoLength: report.videoLength,
                            presentationTimestampUs: report.presentationTimestampUs,
                            pairedVideoURL: vidURL,
                            status: .ready
                        )
                    )
                    continue
                }

                // 2) Even WITHOUT gallery permission, PhotosPicker can transfer PHLivePhoto directly (image + paired MOV).
                if let livePhoto = try? await pickerItem.loadTransferable(type: PHLivePhoto.self),
                   let (imgURL, vidURL) = try? await PhotosGalleryService.exportLivePhotoFiles(livePhoto, workingDir: batchDir),
                   let report = try? inspectFile(path: imgURL.path),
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
                            fileSize: report.fileSize,
                            assetId: report.assetId,
                            videoLength: report.videoLength,
                            presentationTimestampUs: report.presentationTimestampUs,
                            pairedVideoURL: vidURL,
                            status: .ready
                        )
                    )
                    continue
                }

                guard let data = try? await pickerItem.loadTransferable(type: Data.self) else { continue }
                let ext = inferPickerExtension(pickerItem)
                let filename = "photo_\(UUID().uuidString.prefix(8)).\(ext)"
                let fileURL = batchDir.appendingPathComponent(filename)
                do {
                    try data.write(to: fileURL, options: .atomic)
                    let report = try inspectFile(path: fileURL.path)
                    switch report.kind {
                    case .motionPhoto:
                        pending.append(
                            MediaTaskItem(
                                id: UUID().uuidString,
                                assetIdentifier: nil,
                                inputURL: fileURL,
                                displayName: filename,
                                kind: report.kind,
                                imageFormat: report.imageFormat,
                                fileSize: report.fileSize,
                                assetId: report.assetId,
                                videoLength: report.videoLength,
                                presentationTimestampUs: report.presentationTimestampUs,
                                pairedVideoURL: nil,
                                status: .ready
                            )
                        )
                    case .livePhotoImage, .stillImage:
                        let msg = report.kind == .livePhotoImage
                            ? L10n.s("这是苹果实况照片，请切到“相册”页扫描，或用“选文件”同时选入对应的 .mov", "Apple Live Photo — use the Gallery tab or pick the matching .mov via Files")
                            : L10n.s("这是普通静态照片（不含动态视频）；如为实况照片请同时选 .mov", "Ordinary still photo; for Live Photos also pick its .mov via Files")
                        pending.append(
                            MediaTaskItem(
                                id: UUID().uuidString,
                                assetIdentifier: nil,
                                inputURL: fileURL,
                                displayName: filename,
                                kind: report.kind,
                                imageFormat: report.imageFormat,
                                fileSize: report.fileSize,
                                assetId: report.assetId,
                                videoLength: report.videoLength,
                                presentationTimestampUs: report.presentationTimestampUs,
                                pairedVideoURL: nil,
                                status: .skipped,
                                message: msg
                            )
                        )
                    default:
                        break
                    }
                } catch {
                    // Skip unreadable transfer
                }
            }

            importItems.append(contentsOf: pending)
            if selectedItemID == nil { selectedItemID = importItems.first?.id }
            isProcessing = false
        }
    }

    func importFileURLs(_ urls: [URL]) {
        guard !urls.isEmpty else { return }
        Task {
            isProcessing = true
            statusBanner = nil
            let batchDir = workRoot.appendingPathComponent("import_\(Int(Date().timeIntervalSince1970 * 1000))", isDirectory: true)
            try? FileManager.default.createDirectory(at: batchDir, withIntermediateDirectories: true)

            var copied: [(URL, FfiInspectReport)] = []
            for url in urls {
                let accessed = url.startAccessingSecurityScopedResource()
                defer { if accessed { url.stopAccessingSecurityScopedResource() } }
                let dest = uniqueFileURL(in: batchDir, filename: url.lastPathComponent)
                do {
                    try FileManager.default.copyItem(at: url, to: dest)
                    let report = try inspectFile(path: dest.path)
                    copied.append((dest, report))
                } catch {
                    // Ignore invalid files
                }
            }

            var pairedVideos = Set<String>()
            var pending: [MediaTaskItem] = []

            for (fileURL, report) in copied {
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
                            fileSize: report.fileSize,
                            assetId: report.assetId,
                            videoLength: report.videoLength,
                            presentationTimestampUs: report.presentationTimestampUs,
                            pairedVideoURL: nil,
                            status: .ready
                        )
                    )
                case .livePhotoImage, .stillImage:
                    let pairPath = findLivePhotoPair(imagePath: fileURL.path)
                    if let pairPath { pairedVideos.insert(pairPath) }
                    let msg: String? = pairPath == nil ? (
                        report.kind == .livePhotoImage
                            ? L10n.s("苹果实况照片，请同时选入同名的 .mov 视频", "Apple Live Photo — select its matching .mov video together")
                            : L10n.s("普通静态照片；如为实况图请同时选入 .mov", "Still photo; for Live Photos also pick .mov")
                    ) : nil
                    pending.append(
                        MediaTaskItem(
                            id: UUID().uuidString,
                            assetIdentifier: nil,
                            inputURL: fileURL,
                            displayName: fileURL.lastPathComponent,
                            kind: report.kind,
                            imageFormat: report.imageFormat,
                            fileSize: report.fileSize,
                            assetId: report.assetId,
                            videoLength: report.videoLength,
                            presentationTimestampUs: report.presentationTimestampUs,
                            pairedVideoURL: pairPath.map { URL(fileURLWithPath: $0) },
                            status: pairPath == nil ? .skipped : .ready,
                            message: msg
                        )
                    )
                default:
                    break
                }
            }

            for (fileURL, report) in copied {
                if (report.kind == .livePhotoVideo || report.kind == .video) && !pairedVideos.contains(fileURL.path) {
                    pending.append(
                        MediaTaskItem(
                            id: UUID().uuidString,
                            assetIdentifier: nil,
                            inputURL: fileURL,
                            displayName: fileURL.lastPathComponent,
                            kind: report.kind,
                            imageFormat: report.imageFormat,
                            fileSize: report.fileSize,
                            assetId: report.assetId,
                            videoLength: report.videoLength,
                            presentationTimestampUs: report.presentationTimestampUs,
                            pairedVideoURL: nil,
                            status: .skipped,
                            message: L10n.s("单独的视频文件，请与同名照片一起选入", "Standalone video — pick together with its matching photo")
                        )
                    )
                }
            }

            importItems.append(contentsOf: pending)
            if selectedItemID == nil { selectedItemID = importItems.first?.id }
            isProcessing = false
        }
    }

    func removeImportItem(_ id: String) {
        importItems.removeAll { $0.id == id }
        if selectedItemID == id { selectedItemID = importItems.first?.id }
    }

    func clearCompletedImports() {
        importItems.removeAll { $0.status == .done }
        if !importItems.contains(where: { $0.id == selectedItemID }) {
            selectedItemID = importItems.first?.id
        }
        statusBanner = nil
    }

    func convertImportQueue() {
        let targets = importItems.filter { $0.isConvertible && $0.status != .done }
        runBatchConvert(targets: targets, isGallery: false)
    }

    func convertSelectedGalleryItems() {
        let targets = galleryItems.filter { $0.selected && $0.isConvertible && $0.status != .done }
        runBatchConvert(targets: targets, isGallery: true)
    }

    func retryItem(_ id: String, isGallery: Bool) {
        let list = isGallery ? galleryItems : importItems
        guard let target = list.first(where: { $0.id == id && $0.isConvertible }) else { return }
        runBatchConvert(targets: [target], isGallery: isGallery)
    }

    func cancelConversion() {
        conversionTask?.cancel()
        conversionTask = nil
        isProcessing = false
        convertDone = 0
        convertTotal = 0
        for idx in galleryItems.indices where galleryItems[idx].status == .converting {
            galleryItems[idx].status = .ready
        }
        for idx in importItems.indices where importItems[idx].status == .converting {
            importItems[idx].status = .ready
        }
        statusBanner = L10n.s("已取消转换", "Conversion cancelled")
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
        let activePaths = Set(importItems.flatMap { item -> [String] in
            var paths: [String] = []
            if let p = item.inputURL?.path { paths.append(p) }
            if let v = item.pairedVideoURL?.path { paths.append(v) }
            paths.append(contentsOf: item.outputURLs.map(\.path))
            return paths
        })

        let root = workRoot
        Task.detached {
            let fm = FileManager.default
            if let children = try? fm.contentsOfDirectory(at: root, includingPropertiesForKeys: nil) {
                for child in children {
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
        let outDir = workRoot.appendingPathComponent("out_\(Int(Date().timeIntervalSince1970 * 1000))", isDirectory: true)
        let tmpDir = workRoot.appendingPathComponent("convert_tmp_\(Int(Date().timeIntervalSince1970 * 1000))", isDirectory: true)
        try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
        try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)

        isProcessing = true
        convertDone = 0
        convertTotal = targets.count
        statusBanner = nil

        conversionTask = Task {
            defer {
                try? FileManager.default.removeItem(at: tmpDir)
                isProcessing = false
                convertDone = 0
                convertTotal = 0
                conversionTask = nil
            }

            var okCount = 0
            var failCount = 0
            var cancelled = false

            for item in targets {
                if Task.isCancelled {
                    cancelled = true
                    break
                }
                updateItem(id: item.id, isGallery: isGallery) {
                    $0.status = .converting
                    $0.message = nil
                }

                do {
                    let resolvedInputURL: URL
                    let resolvedVideoURL: URL?

                    if let localURL = item.inputURL {
                        resolvedInputURL = localURL
                        resolvedVideoURL = item.pairedVideoURL
                    } else if let assetID = item.assetIdentifier {
                        let (img, vid) = try await PhotosGalleryService.exportAssetFiles(
                            localIdentifier: assetID,
                            workingDir: tmpDir
                        )
                        resolvedInputURL = img
                        resolvedVideoURL = vid
                    } else {
                        throw FfiError.Message(message: "Missing input source")
                    }

                    let outs: [URL]
                    let msg: String

                    let resolvedTarget: TargetFormat
                    switch targetFormat {
                    case .auto:
                        resolvedTarget = item.isMotionPhoto ? .livePhoto : .motionPhoto
                    default:
                        resolvedTarget = targetFormat
                    }

                    switch resolvedTarget {
                    case .livePhoto:
                        guard item.isMotionPhoto else {
                            throw FfiError.Message(message: L10n.s("当前文件已是苹果实况照片", "Already an Apple Live Photo"))
                        }
                        let res = try convertMotionToLive(
                            inputPath: resolvedInputURL.path,
                            outputDir: outDir.path,
                            overwrite: true,
                            assetId: nil,
                            mode: mode,
                            transcoder: tc
                        )
                        let imgOut = URL(fileURLWithPath: res.imagePath)
                        let vidOut = URL(fileURLWithPath: res.videoPath)
                        outs = [imgOut, vidOut]
                        if saveToPhotos {
                            try await PhotosGalleryService.saveLivePhotoToLibrary(imageURL: imgOut, videoURL: vidOut)
                        }
                        msg = L10n.s("已转为苹果实况照片", "Converted to Live Photo")
                    case .motionPhoto:
                        let res = try convertLiveToMotion(
                            imagePath: resolvedInputURL.path,
                            videoPath: resolvedVideoURL?.path,
                            outputDir: outDir.path,
                            overwrite: true,
                            mode: mode,
                            transcoder: tc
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
                            outputDir: outDir.path,
                            overwrite: true,
                            mode: mode,
                            transcoder: tc
                        )
                        let huaweiOut = URL(fileURLWithPath: res.outputPath)
                        outs = [huaweiOut]
                        if saveToPhotos {
                            try await PhotosGalleryService.saveMotionPhotoToLibrary(imageURL: huaweiOut)
                        }
                        msg = L10n.s("已转为华为/鸿蒙动态照片", "Converted to Huawei/HarmonyOS Live Photo")
                    case .auto:
                        fatalError("Unreachable")
                    }

                    okCount += 1
                    updateItem(id: item.id, isGallery: isGallery) {
                        $0.status = .done
                        $0.selected = false
                        $0.outputURLs = outs
                        $0.message = msg
                    }
                } catch is CancellationError {
                    cancelled = true
                    updateItem(id: item.id, isGallery: isGallery) {
                        $0.status = .ready
                    }
                    break
                } catch {
                    failCount += 1
                    updateItem(id: item.id, isGallery: isGallery) {
                        $0.status = .failed
                        $0.message = error.localizedDescription
                    }
                }
                convertDone = okCount + failCount
            }

            if !cancelled {
                statusBanner = L10n.s(
                    "转换完成：成功 \(okCount) 张，失败 \(failCount) 张",
                    "Finished: \(okCount) succeeded, \(failCount) failed"
                )
                if saveToPhotos && okCount > 0 && hasGalleryPermission {
                    scanGallery()
                }
            }
        }
    }

    private func updateItem(id: String, isGallery: Bool, mutate: (inout MediaTaskItem) -> Void) {
        if isGallery {
            if let idx = galleryItems.firstIndex(where: { $0.id == id }) {
                mutate(&galleryItems[idx])
            }
        } else {
            if let idx = importItems.firstIndex(where: { $0.id == id }) {
                mutate(&importItems[idx])
            }
        }
    }

    private func applyGalleryScanResults(_ scanned: [ScannedGalleryAsset]) {
        let existingById = Dictionary(uniqueKeysWithValues: galleryItems.map { ($0.id, $0) })
        let updated = scanned.map { asset in
            let prev = existingById[asset.id]
            return MediaTaskItem(
                id: asset.id,
                assetIdentifier: asset.id,
                inputURL: nil,
                displayName: asset.displayName,
                kind: asset.isMotionPhoto ? .motionPhoto : .livePhotoImage,
                imageFormat: asset.imageFormat,
                fileSize: asset.fileSize,
                assetId: asset.assetId,
                videoLength: asset.videoLength,
                presentationTimestampUs: asset.presentationTimestampUs,
                pairedVideoURL: nil,
                status: prev?.status ?? .ready,
                outputURLs: prev?.outputURLs ?? [],
                message: prev?.message,
                selected: prev?.selected ?? false
            )
        }
        if updated != galleryItems {
            galleryItems = updated
        }
        if activeTab == .gallery && selectedItemID == nil {
            selectedItemID = galleryItems.first?.id
        }
    }

    private func cleanupStaleWorkDirs() {
        let root = workRoot
        Task.detached(priority: .utility) {
            let fm = FileManager.default
            let cutoff = Date().addingTimeInterval(-24 * 60 * 60)
            guard let children = try? fm.contentsOfDirectory(
                at: root,
                includingPropertiesForKeys: [.contentModificationDateKey]
            ) else { return }

            for child in children {
                let name = child.lastPathComponent
                guard name.hasPrefix("import_") || name.hasPrefix("out_") || name.hasPrefix("convert_tmp_") else {
                    continue
                }
                let mod = (try? child.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? Date()
                if mod < cutoff {
                    try? fm.removeItem(at: child)
                }
            }
        }
    }

    @available(iOS 16.0, *)
    private func inferPickerExtension(_ item: PhotosPickerItem) -> String {
        if item.supportedContentTypes.contains(.heic) || item.supportedContentTypes.contains(.heif) {
            return "heic"
        }
        return "jpg"
    }

    private func uniqueFileURL(in dir: URL, filename: String) -> URL {
        var dest = dir.appendingPathComponent(filename)
        if FileManager.default.fileExists(atPath: dest.path) {
            let stem = dest.deletingPathExtension().lastPathComponent
            let ext = dest.pathExtension
            let suffix = String(UUID().uuidString.prefix(5))
            dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem)_\(suffix)" : "\(stem)_\(suffix).\(ext)")
        }
        return dest
    }

    private nonisolated static func directorySize(at url: URL) -> Int64 {
        let fm = FileManager.default
        guard let enumerator = fm.enumerator(
            at: url,
            includingPropertiesForKeys: [.isRegularFileKey, .fileSizeKey]
        ) else { return 0 }
        var total: Int64 = 0
        for case let fileURL as URL in enumerator {
            guard let vals = try? fileURL.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey]),
                  vals.isRegularFile == true
            else { continue }
            total += Int64(vals.fileSize ?? 0)
        }
        return total
    }
}

private final class PhotoLibraryObserver: NSObject, PHPhotoLibraryChangeObserver, @unchecked Sendable {
    private let onChange: @MainActor () -> Void

    init(onChange: @escaping @MainActor () -> Void) {
        self.onChange = onChange
    }

    func photoLibraryDidChange(_ changeInstance: PHChange) {
        Task { @MainActor in
            onChange()
        }
    }
}
