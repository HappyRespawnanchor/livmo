import Foundation
import ImageIO
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import Photos
import UIKit
import UniformTypeIdentifiers

struct GalleryAssetDetails: Sendable {
    let fileSize: UInt64
    let pairedVideoSize: UInt64?
    let pairedVideoName: String?
    let pixelWidth: Int
    let pixelHeight: Int
    let creationDate: Date?
    let hasHdrGainMap: Bool
}

struct ScannedGalleryAsset: Identifiable, Hashable {
    let id: String
    let displayName: String
    let dateAdded: TimeInterval
    let isMotionPhoto: Bool
    let isLivePhoto: Bool
    let imageFormat: String?
    let motionVersion: String?
    let fileSize: UInt64
    let assetId: String?
    let videoOffset: UInt64?
    let videoLength: UInt64?
    let presentationTimestampUs: Int64?
}

struct CachedGalleryEntry: Codable {
    let localIdentifier: String
    let modifiedTimestamp: TimeInterval
    let creationTimestamp: TimeInterval
    let displayName: String
    let kindName: String
    let imageFormat: String?
    var motionVersion: String? = nil
    let assetId: String?
    var videoOffset: UInt64? = nil
    let videoLength: UInt64?
    let presentationTimestampUs: Int64?
    let fileSize: UInt64
}

struct GalleryIndexFile: Codable {
    static let currentVersion = 2
    var version: Int = currentVersion
    var entries: [String: CachedGalleryEntry] = [:]
}

final class GalleryIndexStore: @unchecked Sendable {
    static let shared = GalleryIndexStore()

    private let lock = NSLock()
    private let fileURL: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        try? FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        // Clean up legacy v1 cache file if present
        let legacyURL = base.appendingPathComponent("gallery_index_v1.json")
        if FileManager.default.fileExists(atPath: legacyURL.path) {
            try? FileManager.default.removeItem(at: legacyURL)
        }
        return base.appendingPathComponent("gallery_index_v2.json")
    }()

    var cacheFileSizeBytes: Int64 {
        lock.lock()
        defer { lock.unlock() }
        let attrs = try? FileManager.default.attributesOfItem(atPath: fileURL.path)
        return (attrs?[.size] as? NSNumber)?.int64Value ?? 0
    }

    func load() -> GalleryIndexFile {
        lock.lock()
        defer { lock.unlock() }
        guard let data = try? Data(contentsOf: fileURL),
              let decoded = try? JSONDecoder().decode(GalleryIndexFile.self, from: data),
              decoded.version == GalleryIndexFile.currentVersion
        else {
            return GalleryIndexFile()
        }
        return decoded
    }

    func save(_ index: GalleryIndexFile) {
        lock.lock()
        defer { lock.unlock() }
        guard let data = try? JSONEncoder().encode(index) else { return }
        try? data.write(to: fileURL, options: .atomic)
    }

    func clear() {
        lock.lock()
        defer { lock.unlock() }
        try? FileManager.default.removeItem(at: fileURL)
    }
}

enum PhotosGalleryService {

    static func saveLivePhotoToLibrary(
        imageURL: URL,
        videoURL: URL,
        assetId: String? = nil,
        stillImageTimeUs: Int64 = 0
    ) async throws {
        let resolvedAssetId: String = {
            if let assetId, !assetId.isEmpty { return assetId }
            #if canImport(LivmoFFI)
            if let inspected = try? inspectFile(path: imageURL.path).assetId, !inspected.isEmpty {
                return inspected
            }
            #endif
            return UUID().uuidString.uppercased()
        }()

        let stageDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("livmo_save_\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: stageDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: stageDir) }

        let stem = "IMG_\(String(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(8)))"

        // 1) Fast lossless / ImageIO-verified attempt
        do {
            let stagedPhoto = try await Task.detached(priority: .userInitiated) {
                try AppleMediaTranscoder.ensureLivePhotoStillImage(
                    sourceURL: imageURL,
                    workingDir: stageDir,
                    stem: stem,
                    assetId: resolvedAssetId,
                    preferHeic: false
                )
            }.value
            let stagedVideo = stageDir.appendingPathComponent("\(stem).MOV")
            try? FileManager.default.removeItem(at: stagedVideo)
            try FileManager.default.copyItem(at: videoURL, to: stagedVideo)
            try await performLivePhotoCreation(photoURL: stagedPhoto, videoURL: stagedVideo)
            return
        } catch {
            // 2) Fallback for strict iOS 15–18 PhotoKit validation (error 3302):
            //    re-emit image as HEIC with `{MakerApple}[17]` + bit-exact native `AVAssetWriter(.mov)`.
            let fallbackStem = "\(stem)_H"
            let fallbackPhoto = try await Task.detached(priority: .userInitiated) {
                try AppleMediaTranscoder.ensureLivePhotoStillImage(
                    sourceURL: imageURL,
                    workingDir: stageDir,
                    stem: fallbackStem,
                    assetId: resolvedAssetId,
                    preferHeic: true
                )
            }.value
            let fallbackVideo = stageDir.appendingPathComponent("\(fallbackStem).MOV")
            try await Task.detached(priority: .userInitiated) {
                try AppleMediaTranscoder.remuxLivePhotoMovNatively(
                    inputURL: videoURL,
                    outputURL: fallbackVideo,
                    assetId: resolvedAssetId,
                    stillImageTimeUs: stillImageTimeUs
                )
            }.value
            try await performLivePhotoCreation(photoURL: fallbackPhoto, videoURL: fallbackVideo)
        }
    }

    private static func performLivePhotoCreation(photoURL: URL, videoURL: URL) async throws {
        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            let photoOptions = PHAssetResourceCreationOptions()
            photoOptions.originalFilename = photoURL.lastPathComponent
            photoOptions.shouldMoveFile = true
            request.addResource(with: .photo, fileURL: photoURL, options: photoOptions)

            let videoOptions = PHAssetResourceCreationOptions()
            videoOptions.originalFilename = videoURL.lastPathComponent
            videoOptions.shouldMoveFile = true
            request.addResource(with: .pairedVideo, fileURL: videoURL, options: videoOptions)
        }
    }

    static func saveMotionPhotoToLibrary(imageURL: URL) async throws {
        let stageDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("livmo_save_m_\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: stageDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: stageDir) }

        let stagedURL = stageDir.appendingPathComponent(imageURL.lastPathComponent)
        try FileManager.default.copyItem(at: imageURL, to: stagedURL)

        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            let options = PHAssetResourceCreationOptions()
            options.originalFilename = stagedURL.lastPathComponent
            options.shouldMoveFile = true
            request.addResource(with: .photo, fileURL: stagedURL, options: options)
        }
    }

    static func deleteAssets(localIdentifiers: [String]) async throws {
        guard !localIdentifiers.isEmpty else { return }
        let fetchResult = PHAsset.fetchAssets(withLocalIdentifiers: localIdentifiers, options: nil)
        guard fetchResult.count > 0 else { return }
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetChangeRequest.deleteAssets(fetchResult)
        }
    }

    static func exportAssetFiles(
        localIdentifier: String,
        workingDir: URL,
        onProgress: (@Sendable (Double) -> Void)? = nil
    ) async throws -> (URL, URL?) {
        let fetchResult = PHAsset.fetchAssets(withLocalIdentifiers: [localIdentifier], options: nil)
        guard let asset = fetchResult.firstObject else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 404,
                userInfo: [NSLocalizedDescriptionKey: L10n.s("未在系统相册中找到该照片", "Photo asset not found in library")]
            )
        }

        let resources = PHAssetResource.assetResources(for: asset)
        return try await exportResources(resources, workingDir: workingDir, allowNetwork: true, onProgress: onProgress)
    }

    static func exportLivePhotoFiles(
        _ livePhoto: PHLivePhoto,
        workingDir: URL,
        onProgress: (@Sendable (Double) -> Void)? = nil
    ) async throws -> (URL, URL?) {
        let resources = PHAssetResource.assetResources(for: livePhoto)
        return try await exportResources(resources, workingDir: workingDir, allowNetwork: true, onProgress: onProgress)
    }

    private static func exportResources(
        _ resources: [PHAssetResource],
        workingDir: URL,
        allowNetwork: Bool,
        onProgress: (@Sendable (Double) -> Void)? = nil
    ) async throws -> (URL, URL?) {
        guard let photoResource = preferredPhotoResource(from: resources) else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 404,
                userInfo: [NSLocalizedDescriptionKey: L10n.s("未能读取照片原始资源", "No image resource on asset")]
            )
        }

        let rawPhotoName = sanitizeFilename(photoResource.originalFilename, fallback: "photo.jpg")
        let photoURL = uniqueURL(in: workingDir, filename: rawPhotoName)
        try? FileManager.default.removeItem(at: photoURL)
        try await writeAssetResource(photoResource, to: photoURL, allowNetwork: allowNetwork, onProgress: onProgress)

        var videoURL: URL?
        if let videoResource = resources.first(where: { $0.type == .fullSizePairedVideo })
            ?? resources.first(where: { $0.type == .pairedVideo })
        {
            let stem = photoURL.deletingPathExtension().lastPathComponent
            let ext = URL(fileURLWithPath: videoResource.originalFilename).pathExtension
            let vidName = "\(stem).\(ext.isEmpty ? "mov" : ext)"
            let dest = workingDir.appendingPathComponent(vidName)
            try? FileManager.default.removeItem(at: dest)
            try await writeAssetResource(videoResource, to: dest, allowNetwork: allowNetwork, onProgress: onProgress)
            videoURL = dest
        }

        return (photoURL, videoURL)
    }

    private static func uniqueURL(in dir: URL, filename: String) -> URL {
        var dest = dir.appendingPathComponent(filename)
        if FileManager.default.fileExists(atPath: dest.path) {
            let stem = dest.deletingPathExtension().lastPathComponent
            let ext = dest.pathExtension
            let suffix = String(UUID().uuidString.prefix(5))
            dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem)_\(suffix)" : "\(stem)_\(suffix).\(ext)")
        }
        return dest
    }

    static func scanIncremental(
        onProgress: @escaping @Sendable (Int, Int, Int) -> Void,
        onPartialResults: @escaping @Sendable ([ScannedGalleryAsset]) -> Void
    ) async throws -> [ScannedGalleryAsset] {
        var index = GalleryIndexStore.shared.load()

        let options = PHFetchOptions()
        options.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        let fetchResult = PHAsset.fetchAssets(with: .image, options: options)

        var currentIds = Set<String>(minimumCapacity: fetchResult.count)
        var pendingMotionCheck: [PHAsset] = []
        var instantCount = 0

        fetchResult.enumerateObjects { asset, _, _ in
            let id = asset.localIdentifier
            currentIds.insert(id)
            let modTs = asset.modificationDate?.timeIntervalSince1970 ?? asset.creationDate?.timeIntervalSince1970 ?? 0

            if let cached = index.entries[id], abs(cached.modifiedTimestamp - modTs) < 0.001 {
                if cached.kindName == "motion" || cached.kindName == "live" {
                    instantCount += 1
                }
                return
            }

            let createTs = asset.creationDate?.timeIntervalSince1970 ?? modTs

            // Apple Live Photos are indexed natively by Photos — zero PHAssetResource IPC or file I/O needed!
            if asset.mediaSubtypes.contains(.photoLive) {
                let rawName = (asset.value(forKey: "filename") as? String) ?? "LivePhoto.heic"
                let uti = asset.value(forKey: "uniformTypeIdentifier") as? String
                let fmt = inferImageFormat(uti: uti, filename: rawName)
                index.entries[id] = CachedGalleryEntry(
                    localIdentifier: id,
                    modifiedTimestamp: modTs,
                    creationTimestamp: createTs,
                    displayName: rawName,
                    kindName: "live",
                    imageFormat: fmt,
                    assetId: nil,
                    videoOffset: nil,
                    videoLength: nil,
                    presentationTimestampUs: nil,
                    fileSize: 0
                )
                instantCount += 1
                return
            }

            // Skip screenshots and obvious non-JPEG/HEIC formats without touching PHAssetResource.
            if asset.mediaSubtypes.contains(.photoScreenshot) {
                index.entries[id] = CachedGalleryEntry(
                    localIdentifier: id,
                    modifiedTimestamp: modTs,
                    creationTimestamp: createTs,
                    displayName: (asset.value(forKey: "filename") as? String) ?? "Screenshot.png",
                    kindName: "still",
                    imageFormat: nil,
                    assetId: nil,
                    videoOffset: nil,
                    videoLength: nil,
                    presentationTimestampUs: nil,
                    fileSize: 0
                )
                return
            }

            if let rawName = (asset.value(forKey: "filename") as? String)?.lowercased() {
                let isCandidateExt = rawName.hasSuffix(".jpg")
                    || rawName.hasSuffix(".jpeg")
                    || rawName.hasSuffix(".heic")
                    || rawName.hasSuffix(".heif")
                if !isCandidateExt {
                    index.entries[id] = CachedGalleryEntry(
                        localIdentifier: id,
                        modifiedTimestamp: modTs,
                        creationTimestamp: createTs,
                        displayName: rawName,
                        kindName: "still",
                        imageFormat: nil,
                        assetId: nil,
                        videoOffset: nil,
                        videoLength: nil,
                        presentationTimestampUs: nil,
                        fileSize: 0
                    )
                    return
                }
            }

            pendingMotionCheck.append(asset)
        }

        // Prune deleted assets
        let beforeCount = index.entries.count
        index.entries = index.entries.filter { currentIds.contains($0.key) }
        let pruned = index.entries.count != beforeCount

        if pendingMotionCheck.isEmpty {
            if pruned || instantCount > 0 {
                GalleryIndexStore.shared.save(index)
            }
            return buildDynamicList(from: index)
        }

        // Emit cached + native Live Photos right away before streaming Motion Photo checks
        onPartialResults(buildDynamicList(from: index))

        let totalNew = pendingMotionCheck.count
        var inspectedNew = 0
        var dynamicCount = instantCount
        var checkpointCounter = 0
        var lastProgressEmit = CFAbsoluteTimeGetCurrent()
        var lastPartialEmit = lastProgressEmit
        var pendingPartialUpdate = false

        let chunkSize = 24
        for start in stride(from: 0, to: totalNew, by: chunkSize) {
            try Task.checkCancellation()
            let end = min(start + chunkSize, totalNew)
            let chunk = Array(pendingMotionCheck[start..<end])

            let batchResults = await withTaskGroup(of: CachedGalleryEntry?.self) { group in
                for asset in chunk {
                    group.addTask {
                        await inspectAssetForMotionPhoto(asset)
                    }
                }
                var out: [CachedGalleryEntry] = []
                for await item in group {
                    if let item { out.append(item) }
                }
                return out
            }

            for entry in batchResults {
                index.entries[entry.localIdentifier] = entry
                if entry.kindName == "motion" {
                    dynamicCount += 1
                    pendingPartialUpdate = true
                }
            }

            inspectedNew += chunk.count
            checkpointCounter += chunk.count

            let now = CFAbsoluteTimeGetCurrent()
            if now - lastProgressEmit >= 0.25 || inspectedNew == totalNew {
                lastProgressEmit = now
                onProgress(inspectedNew, totalNew, dynamicCount)
            }

            if pendingPartialUpdate && (now - lastPartialEmit >= 0.45 || inspectedNew == totalNew) {
                lastPartialEmit = now
                pendingPartialUpdate = false
                onPartialResults(buildDynamicList(from: index))
            }

            if checkpointCounter >= 240 {
                checkpointCounter = 0
                GalleryIndexStore.shared.save(index)
            }
        }

        GalleryIndexStore.shared.save(index)
        return buildDynamicList(from: index)
    }

    private static func inspectAssetForMotionPhoto(_ asset: PHAsset) async -> CachedGalleryEntry? {
        let resources = PHAssetResource.assetResources(for: asset)
        guard let photoRes = preferredPhotoResource(from: resources) else { return nil }
        let modTs = asset.modificationDate?.timeIntervalSince1970 ?? asset.creationDate?.timeIntervalSince1970 ?? 0
        let createTs = asset.creationDate?.timeIntervalSince1970 ?? modTs
        let displayName = photoRes.originalFilename
        let size = (photoRes.value(forKey: "fileSize") as? NSNumber)?.uint64Value ?? 0

        let lowerName = displayName.lowercased()
        let uti = photoRes.uniformTypeIdentifier.lowercased()
        let isHeic = uti.contains("heic") || uti.contains("heif") || lowerName.hasSuffix(".heic") || lowerName.hasSuffix(".heif")
        let isJpeg = uti.contains("jpeg") || lowerName.hasSuffix(".jpg") || lowerName.hasSuffix(".jpeg")
        if (!isHeic && !isJpeg) || (size > 0 && size < 16_384) {
            return CachedGalleryEntry(
                localIdentifier: asset.localIdentifier,
                modifiedTimestamp: modTs,
                creationTimestamp: createTs,
                displayName: displayName,
                kindName: "still",
                imageFormat: nil,
                assetId: nil,
                videoOffset: nil,
                videoLength: nil,
                presentationTimestampUs: nil,
                fileSize: size
            )
        }

        // Fast streaming pre-screen (128 KB head + 256 B rolling tail in RAM, zero disk writes for plain still photos).
        switch await precheckMotionSignature(resource: photoRes, isHeic: isHeic) {
        case .unavailableLocally:
            // Photo is likely only in iCloud (isNetworkAccessAllowed = false); skip caching
            // so once it is downloaded locally, future scans will inspect it instead of missing it.
            return nil
        case .confirmedStill:
            return CachedGalleryEntry(
                localIdentifier: asset.localIdentifier,
                modifiedTimestamp: modTs,
                creationTimestamp: createTs,
                displayName: displayName,
                kindName: "still",
                imageFormat: nil,
                assetId: nil,
                videoOffset: nil,
                videoLength: nil,
                presentationTimestampUs: nil,
                fileSize: size
            )
        case .likelyMotion:
            break
        }

        let tempFile = FileManager.default.temporaryDirectory
            .appendingPathComponent("scan_\(UUID().uuidString)_\(sanitizeFilename(displayName, fallback: "img.jpg"))")
        defer { try? FileManager.default.removeItem(at: tempFile) }

        do {
            try await writeAssetResource(photoRes, to: tempFile, allowNetwork: false)
        } catch {
            // Resource is unavailable locally (e.g. iCloud-only); do not cache as still.
            return nil
        }

        do {
            let report = try inspectFile(path: tempFile.path)
            let kindName = report.kind == .motionPhoto ? "motion" : "still"
            return CachedGalleryEntry(
                localIdentifier: asset.localIdentifier,
                modifiedTimestamp: modTs,
                creationTimestamp: createTs,
                displayName: displayName,
                kindName: kindName,
                imageFormat: report.imageFormat,
                motionVersion: report.motionVersion,
                assetId: report.assetId,
                videoOffset: report.videoOffset,
                videoLength: report.videoLength,
                presentationTimestampUs: report.presentationTimestampUs,
                fileSize: report.fileSize
            )
        } catch {
            return CachedGalleryEntry(
                localIdentifier: asset.localIdentifier,
                modifiedTimestamp: modTs,
                creationTimestamp: createTs,
                displayName: displayName,
                kindName: "still",
                imageFormat: nil,
                assetId: nil,
                videoOffset: nil,
                videoLength: nil,
                presentationTimestampUs: nil,
                fileSize: size
            )
        }
    }

    private static let headMarkers: [Data] = [
        Data("MotionPhoto".utf8),
        Data("MicroVideo".utf8),
        Data("VCamera".utf8),
        Data("OpCamera".utf8),
        Data("mpvd".utf8),
        Data("sefd".utf8),
        Data("MotionPhoto_Data".utf8),
    ]

    private static let tailMarkers: [Data] = [
        Data("LIVE_".utf8),
        Data("SEFT".utf8),
        Data("MotionPhoto_Data".utf8),
        Data("vivoMediaExtInfo".utf8),
    ]

    private static let appleMakeMarkers: [Data] = [
        Data("Apple\0".utf8),
        Data("Apple iPhone".utf8),
        Data("Apple iPad".utf8),
        Data("Apple Inc.".utf8),
    ]

    private static func containsAny(_ data: Data, markers: [Data]) -> Bool {
        for m in markers where data.range(of: m) != nil {
            return true
        }
        return false
    }

    private enum PrecheckResult {
        case likelyMotion
        case confirmedStill
        case unavailableLocally
    }

    private static func precheckMotionSignature(resource: PHAssetResource, isHeic: Bool) async -> PrecheckResult {
        let headLimit = 131_072
        let tailLimit = 256
        let options = PHAssetResourceRequestOptions()
        options.isNetworkAccessAllowed = false

        return await withCheckedContinuation { continuation in
            let lock = NSLock()
            var head = Data()
            head.reserveCapacity(headLimit)
            var tail = Data()
            tail.reserveCapacity(tailLimit * 2)
            var finished = false
            var requestId: PHAssetResourceDataRequestID = PHInvalidAssetResourceDataRequestID
            let manager = PHAssetResourceManager.default()

            func finish(_ result: PrecheckResult, cancelRequest: Bool) {
                lock.lock()
                if finished {
                    lock.unlock()
                    return
                }
                finished = true
                let req = requestId
                lock.unlock()
                if cancelRequest, req != PHInvalidAssetResourceDataRequestID {
                    manager.cancelDataRequest(req)
                }
                continuation.resume(returning: result)
            }

            let id = manager.requestData(for: resource, options: options) { chunk in
                lock.lock()
                if finished {
                    lock.unlock()
                    return
                }
                if head.count < headLimit {
                    let take = min(headLimit - head.count, chunk.count)
                    head.append(chunk.prefix(take))
                }
                if chunk.count >= tailLimit {
                    tail = Data(chunk.suffix(tailLimit))
                } else {
                    tail.append(chunk)
                    if tail.count > tailLimit {
                        tail.removeFirst(tail.count - tailLimit)
                    }
                }
                let headFull = head.count >= headLimit
                let currentHead = head
                lock.unlock()

                if containsAny(currentHead, markers: headMarkers) {
                    finish(.likelyMotion, cancelRequest: true)
                    return
                }
                // Non-live Apple-shot HEIC photos never carry Android Motion Photo / Huawei `LIVE_` trailers.
                // (Only apply to HEIC so Livmo-exported Huawei `.jpg` files converted from iPhone photos still reach the `LIVE_` tail check.)
                if isHeic && headFull && containsAny(currentHead, markers: appleMakeMarkers) {
                    finish(.confirmedStill, cancelRequest: true)
                }
            } completionHandler: { error in
                lock.lock()
                if finished {
                    lock.unlock()
                    return
                }
                let currentHead = head
                let currentTail = tail
                lock.unlock()

                if error != nil {
                    finish(.unavailableLocally, cancelRequest: false)
                    return
                }
                let matched = containsAny(currentHead, markers: headMarkers)
                    || containsAny(currentTail, markers: tailMarkers)
                finish(matched ? .likelyMotion : .confirmedStill, cancelRequest: false)
            }

            lock.lock()
            requestId = id
            let alreadyFinished = finished
            lock.unlock()
            if alreadyFinished && id != PHInvalidAssetResourceDataRequestID {
                manager.cancelDataRequest(id)
            }
        }
    }

    private static func buildDynamicList(from index: GalleryIndexFile) -> [ScannedGalleryAsset] {
        index.entries.values
            .filter { $0.kindName == "motion" || $0.kindName == "live" }
            .sorted {
                if $0.creationTimestamp != $1.creationTimestamp {
                    return $0.creationTimestamp > $1.creationTimestamp
                }
                return $0.localIdentifier > $1.localIdentifier
            }
            .map { entry in
                ScannedGalleryAsset(
                    id: entry.localIdentifier,
                    displayName: entry.displayName,
                    dateAdded: entry.creationTimestamp,
                    isMotionPhoto: entry.kindName == "motion",
                    isLivePhoto: entry.kindName == "live",
                    imageFormat: entry.imageFormat,
                    motionVersion: entry.motionVersion,
                    fileSize: entry.fileSize,
                    assetId: entry.assetId,
                    videoOffset: entry.videoOffset,
                    videoLength: entry.videoLength,
                    presentationTimestampUs: entry.presentationTimestampUs
                )
            }
    }

    private static func preferredPhotoResource(from resources: [PHAssetResource]) -> PHAssetResource? {
        resources.first(where: { $0.type == .fullSizePhoto })
            ?? resources.first(where: { $0.type == .photo })
            ?? resources.first(where: { $0.type == .alternatePhoto })
    }

    private static func writeAssetResource(
        _ resource: PHAssetResource,
        to url: URL,
        allowNetwork: Bool,
        onProgress: (@Sendable (Double) -> Void)? = nil
    ) async throws {
        let options = PHAssetResourceRequestOptions()
        options.isNetworkAccessAllowed = allowNetwork
        if allowNetwork, let onProgress {
            options.progressHandler = { progress in
                onProgress(progress)
            }
        }
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            let lock = NSLock()
            var resumed = false
            PHAssetResourceManager.default().writeData(for: resource, toFile: url, options: options) { error in
                lock.lock()
                if resumed {
                    lock.unlock()
                    return
                }
                resumed = true
                lock.unlock()
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: ())
                }
            }
        }
    }

    static func loadAssetDetails(localIdentifier: String) async -> GalleryAssetDetails? {
        let fetchResult = PHAsset.fetchAssets(withLocalIdentifiers: [localIdentifier], options: nil)
        guard let asset = fetchResult.firstObject else { return nil }
        let resources = PHAssetResource.assetResources(for: asset)
        let photoRes = preferredPhotoResource(from: resources)
        let videoRes = resources.first(where: { $0.type == .fullSizePairedVideo })
            ?? resources.first(where: { $0.type == .pairedVideo })
        let photoSize = (photoRes?.value(forKey: "fileSize") as? NSNumber)?.uint64Value ?? 0
        let videoSize = (videoRes?.value(forKey: "fileSize") as? NSNumber)?.uint64Value
        let videoName = videoRes?.originalFilename
        let hasHdr = await checkAssetHasHdrGainMap(asset)
        return GalleryAssetDetails(
            fileSize: photoSize,
            pairedVideoSize: videoSize,
            pairedVideoName: videoName,
            pixelWidth: asset.pixelWidth,
            pixelHeight: asset.pixelHeight,
            creationDate: asset.creationDate,
            hasHdrGainMap: hasHdr
        )
    }

    private static func checkAssetHasHdrGainMap(_ asset: PHAsset) async -> Bool {
        let opts = PHImageRequestOptions()
        opts.version = .current
        opts.deliveryMode = .highQualityFormat
        opts.isNetworkAccessAllowed = false
        opts.isSynchronous = false
        return await withCheckedContinuation { continuation in
            let lock = NSLock()
            var resumed = false
            PHImageManager.default().requestImageDataAndOrientation(for: asset, options: opts) { data, _, _, _ in
                lock.lock()
                if resumed {
                    lock.unlock()
                    return
                }
                resumed = true
                lock.unlock()
                guard let data,
                      let source = CGImageSourceCreateWithData(data as CFData, nil) else {
                    continuation.resume(returning: false)
                    return
                }
                let hasHdr = CGImageSourceCopyAuxiliaryDataInfoAtIndex(
                    source,
                    0,
                    kCGImageAuxiliaryDataTypeHDRGainMap
                ) != nil
                continuation.resume(returning: hasHdr)
            }
        }
    }

    private static func inferImageFormat(uti: String?, filename: String) -> String? {
        let u = (uti ?? "").lowercased()
        let f = filename.lowercased()
        if u.contains("heic") || u.contains("heif") || f.hasSuffix(".heic") || f.hasSuffix(".heif") {
            return "heic"
        }
        if u.contains("jpeg") || f.hasSuffix(".jpg") || f.hasSuffix(".jpeg") {
            return "jpeg"
        }
        return nil
    }

    private static func sanitizeFilename(_ raw: String, fallback: String) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        let safe = (trimmed.isEmpty ? fallback : trimmed)
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: ":", with: "_")
        return safe
    }
}
