import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import Photos
import UIKit
import UniformTypeIdentifiers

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
    let videoLength: UInt64?
    let presentationTimestampUs: Int64?
    let fileSize: UInt64
}

struct GalleryIndexFile: Codable {
    var version: Int = 1
    var entries: [String: CachedGalleryEntry] = [:]
}

final class GalleryIndexStore: @unchecked Sendable {
    static let shared = GalleryIndexStore()

    private let lock = NSLock()
    private let fileURL: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        try? FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        return base.appendingPathComponent("gallery_index_v1.json")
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
              decoded.version == 1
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

    static func saveLivePhotoToLibrary(imageURL: URL, videoURL: URL) async throws {
        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            let photoOptions = PHAssetResourceCreationOptions()
            photoOptions.shouldMoveFile = false
            request.addResource(with: .photo, fileURL: imageURL, options: photoOptions)

            let videoOptions = PHAssetResourceCreationOptions()
            videoOptions.shouldMoveFile = false
            request.addResource(with: .pairedVideo, fileURL: videoURL, options: videoOptions)
        }
    }

    static func saveMotionPhotoToLibrary(imageURL: URL) async throws {
        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            let options = PHAssetResourceCreationOptions()
            options.shouldMoveFile = false
            request.addResource(with: .photo, fileURL: imageURL, options: options)
        }
    }

    static func exportAssetFiles(localIdentifier: String, workingDir: URL) async throws -> (URL, URL?) {
        let fetchResult = PHAsset.fetchAssets(withLocalIdentifiers: [localIdentifier], options: nil)
        guard let asset = fetchResult.firstObject else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 404,
                userInfo: [NSLocalizedDescriptionKey: "Photo asset not found in library"]
            )
        }

        let resources = PHAssetResource.assetResources(for: asset)
        return try await exportResources(resources, workingDir: workingDir)
    }

    static func exportLivePhotoFiles(_ livePhoto: PHLivePhoto, workingDir: URL) async throws -> (URL, URL?) {
        let resources = PHAssetResource.assetResources(for: livePhoto)
        return try await exportResources(resources, workingDir: workingDir)
    }

    private static func exportResources(_ resources: [PHAssetResource], workingDir: URL) async throws -> (URL, URL?) {
        guard let photoResource = preferredPhotoResource(from: resources) else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 404,
                userInfo: [NSLocalizedDescriptionKey: "No image resource on asset"]
            )
        }

        let rawPhotoName = sanitizeFilename(photoResource.originalFilename, fallback: "photo.jpg")
        let photoURL = uniqueURL(in: workingDir, filename: rawPhotoName)
        try? FileManager.default.removeItem(at: photoURL)
        try await writeAssetResource(photoResource, to: photoURL)

        var videoURL: URL?
        if let videoResource = resources.first(where: { $0.type == .fullSizePairedVideo })
            ?? resources.first(where: { $0.type == .pairedVideo })
        {
            let stem = photoURL.deletingPathExtension().lastPathComponent
            let ext = URL(fileURLWithPath: videoResource.originalFilename).pathExtension
            let vidName = "\(stem).\(ext.isEmpty ? "mov" : ext)"
            let dest = workingDir.appendingPathComponent(vidName)
            try? FileManager.default.removeItem(at: dest)
            try await writeAssetResource(videoResource, to: dest)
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

            let resources = PHAssetResource.assetResources(for: asset)
            let photoRes = preferredPhotoResource(from: resources)
            let displayName = photoRes?.originalFilename ?? "Photo.jpg"
            let size = (photoRes?.value(forKey: "fileSize") as? NSNumber)?.uint64Value ?? 0
            let createTs = asset.creationDate?.timeIntervalSince1970 ?? modTs

            // Apple Live Photos are indexed natively by Photos — zero file I/O needed!
            if asset.mediaSubtypes.contains(.photoLive) {
                let uti = photoRes?.uniformTypeIdentifier ?? asset.value(forKey: "uniformTypeIdentifier") as? String
                let fmt = inferImageFormat(uti: uti, filename: displayName)
                index.entries[id] = CachedGalleryEntry(
                    localIdentifier: id,
                    modifiedTimestamp: modTs,
                    creationTimestamp: createTs,
                    displayName: displayName,
                    kindName: "live",
                    imageFormat: fmt,
                    assetId: nil,
                    videoLength: nil,
                    presentationTimestampUs: nil,
                    fileSize: size
                )
                instantCount += 1
                return
            }

            // Skip screenshots / PNG / GIF when scanning for Motion Photos
            let lowerName = displayName.lowercased()
            let uti = (photoRes?.uniformTypeIdentifier ?? "").lowercased()
            let isCandidateType = uti.contains("jpeg") || uti.contains("heic") || uti.contains("heif")
                || lowerName.hasSuffix(".jpg") || lowerName.hasSuffix(".jpeg") || lowerName.hasSuffix(".heic") || lowerName.hasSuffix(".heif")

            if !isCandidateType || (size > 0 && size < 16_384) {
                index.entries[id] = CachedGalleryEntry(
                    localIdentifier: id,
                    modifiedTimestamp: modTs,
                    creationTimestamp: createTs,
                    displayName: displayName,
                    kindName: "still",
                    imageFormat: nil,
                    assetId: nil,
                    videoLength: nil,
                    presentationTimestampUs: nil,
                    fileSize: size
                )
                return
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

        let chunkSize = 16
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

            var foundNewDynamic = false
            for entry in batchResults {
                index.entries[entry.localIdentifier] = entry
                if entry.kindName == "motion" {
                    dynamicCount += 1
                    foundNewDynamic = true
                }
            }

            inspectedNew += chunk.count
            checkpointCounter += chunk.count
            onProgress(inspectedNew, totalNew, dynamicCount)

            if foundNewDynamic || start == 0 {
                onPartialResults(buildDynamicList(from: index))
            }
            if checkpointCounter >= 200 {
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

        let tempFile = FileManager.default.temporaryDirectory
            .appendingPathComponent("scan_\(UUID().uuidString)_\(sanitizeFilename(displayName, fallback: "img.jpg"))")
        defer { try? FileManager.default.removeItem(at: tempFile) }

        do {
            try await writeAssetResource(photoRes, to: tempFile)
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
                videoLength: nil,
                presentationTimestampUs: nil,
                fileSize: 0
            )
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

    private static func writeAssetResource(_ resource: PHAssetResource, to url: URL) async throws {
        let options = PHAssetResourceRequestOptions()
        options.isNetworkAccessAllowed = false
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            PHAssetResourceManager.default().writeData(for: resource, toFile: url, options: options) { error in
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: ())
                }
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
