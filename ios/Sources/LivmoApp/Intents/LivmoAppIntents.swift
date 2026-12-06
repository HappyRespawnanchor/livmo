import AppIntents
import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import UniformTypeIdentifiers

@available(iOS 16.0, *)
enum ShortcutTargetFormatAppEnum: String, AppEnum {
    case auto
    case livePhoto
    case motionPhoto
    case huaweiLive
    case vivoLive

    static var typeDisplayRepresentation: TypeDisplayRepresentation = "Convert Target Format"
    static var caseDisplayRepresentations: [ShortcutTargetFormatAppEnum: DisplayRepresentation] = [
        .auto: "Smart Auto (Live ↔ Motion)",
        .livePhoto: "Apple Live Photo",
        .motionPhoto: "Google Motion Photo",
        .huaweiLive: "Huawei Dynamic Photo",
        .vivoLive: "vivo Live (New)",
    ]
}

@available(iOS 16.0, *)
struct ConvertMediaIntent: AppIntent {
    static var title: LocalizedStringResource = "Convert Live / Motion Photo"
    static var description = IntentDescription(
        "Automatically detect and convert photos or files between Apple Live Photos and Android Motion Photos (Google / Huawei / vivo)."
    )
    static var openAppWhenRun: Bool = false

    @Parameter(title: "Photos or Files")
    var files: [IntentFile]

    @Parameter(title: "Target Format", default: .auto)
    var targetFormat: ShortcutTargetFormatAppEnum

    @Parameter(title: "Compatibility Mode (Transcode HEIC / LPCM)", default: true)
    var compatMode: Bool

    @Parameter(title: "Save to Photos", default: true)
    var saveToPhotos: Bool

    func perform() async throws -> some IntentResult & ReturnsValue<[IntentFile]> {
        guard !files.isEmpty else {
            return .result(value: [])
        }

        let workDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("livmo_shortcut_\(UUID().uuidString)", isDirectory: true)
        let outDir = workDir.appendingPathComponent("out", isDirectory: true)
        try FileManager.default.createDirectory(at: workDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: workDir) }

        var savedInputs: [(URL, FfiInspectReport)] = []
        for (index, item) in files.enumerated() {
            let name = item.filename.isEmpty ? "item_\(index)" : item.filename
            let inputURL = uniqueShortcutURL(in: workDir, filename: name)
            try item.data.write(to: inputURL, options: .atomic)
            let report = try inspectFile(path: inputURL.path)
            savedInputs.append((inputURL, report))
        }

        let videoByStem: [String: URL] = Dictionary(
            savedInputs.compactMap { url, report in
                guard report.kind == .livePhotoVideo || report.kind == .video else { return nil }
                return (url.deletingPathExtension().lastPathComponent.lowercased(), url)
            },
            uniquingKeysWith: { first, _ in first }
        )
        let videoByAssetId: [String: URL] = Dictionary(
            savedInputs.compactMap { url, report in
                guard report.kind == .livePhotoVideo || report.kind == .video,
                      let aid = report.assetId, !aid.isEmpty
                else { return nil }
                return (aid.lowercased(), url)
            },
            uniquingKeysWith: { first, _ in first }
        )
        let allVideos = savedInputs.filter { $0.1.kind == .livePhotoVideo || $0.1.kind == .video }
        let allImages = savedInputs.filter {
            $0.1.kind == .motionPhoto || $0.1.kind == .livePhotoImage || $0.1.kind == .stillImage
        }

        let mode: FfiConvertMode = compatMode ? .compat : .lossless
        let transcoder: FfiTranscoder? = compatMode ? AppleMediaTranscoder() : nil
        var outputs: [IntentFile] = []

        for (index, (url, report)) in allImages.enumerated() {
            let itemOutDir = outDir.appendingPathComponent("\(index)", isDirectory: true)
            try FileManager.default.createDirectory(at: itemOutDir, withIntermediateDirectories: true)

            let stem = url.deletingPathExtension().lastPathComponent.lowercased()
            let pairedVideo: URL? = report.assetId.flatMap { videoByAssetId[$0.lowercased()] }
                ?? videoByStem[stem]
                ?? (allImages.count == 1 && allVideos.count == 1 ? allVideos.first?.0 : nil)

            let resolvedTarget: ShortcutTargetFormatAppEnum
            if targetFormat == .auto {
                resolvedTarget = (report.kind == .motionPhoto && pairedVideo == nil) ? .livePhoto : .motionPhoto
            } else {
                resolvedTarget = targetFormat
            }

            if resolvedTarget == .livePhoto {
                let res: FfiLivePhotoOutput
                if let vid = pairedVideo {
                    let pair = try buildLivePhotoPairNatively(
                        imageURL: url,
                        videoURL: vid,
                        outDir: itemOutDir,
                        stillImageTimeUs: report.presentationTimestampUs ?? 0
                    )
                    res = FfiLivePhotoOutput(
                        imagePath: pair.imageURL.path,
                        videoPath: pair.videoURL.path,
                        assetId: pair.assetId
                    )
                } else if report.kind == .motionPhoto {
                    res = try convertMotionToLive(
                        inputPath: url.path,
                        outputDir: itemOutDir.path,
                        overwrite: true,
                        assetId: nil,
                        mode: mode,
                        transcoder: transcoder
                    )
                } else {
                    continue
                }
                let imgURL = URL(fileURLWithPath: res.imagePath)
                let vidURL = URL(fileURLWithPath: res.videoPath)
                if saveToPhotos {
                    try await PhotosGalleryService.saveLivePhotoToLibrary(
                        imageURL: imgURL,
                        videoURL: vidURL,
                        assetId: res.assetId,
                        stillImageTimeUs: report.presentationTimestampUs ?? 0
                    )
                }
                let imgType: UTType = imgURL.pathExtension.lowercased() == "heic" ? .heic : .jpeg
                outputs.append(IntentFile(data: try Data(contentsOf: imgURL), filename: imgURL.lastPathComponent, type: imgType))
                outputs.append(IntentFile(data: try Data(contentsOf: vidURL), filename: vidURL.lastPathComponent, type: .quickTimeMovie))
            } else {
                if report.kind != .motionPhoto && pairedVideo == nil {
                    continue
                }
                let videoPath = pairedVideo?.path
                let res: FfiMotionPhotoOutput
                switch resolvedTarget {
                case .motionPhoto:
                    res = try convertLiveToMotion(
                        imagePath: url.path,
                        videoPath: videoPath,
                        outputDir: itemOutDir.path,
                        overwrite: true,
                        mode: mode,
                        transcoder: transcoder
                    )
                case .huaweiLive:
                    res = try convertToHuaweiLive(
                        imagePath: url.path,
                        videoPath: videoPath,
                        outputDir: itemOutDir.path,
                        overwrite: true,
                        mode: mode,
                        transcoder: transcoder
                    )
                case .vivoLive:
                    res = try convertToVivoLive(
                        imagePath: url.path,
                        videoPath: videoPath,
                        outputDir: itemOutDir.path,
                        overwrite: true,
                        mode: mode,
                        transcoder: transcoder
                    )
                case .auto, .livePhoto:
                    continue
                }
                let outURL = URL(fileURLWithPath: res.outputPath)
                if saveToPhotos {
                    try await PhotosGalleryService.saveMotionPhotoToLibrary(imageURL: outURL)
                }
                outputs.append(IntentFile(data: try Data(contentsOf: outURL), filename: outURL.lastPathComponent, type: .jpeg))
            }
        }

        return .result(value: outputs)
    }
}

@available(iOS 16.0, *)
struct PairToLivePhotoIntent: AppIntent {
    static var title: LocalizedStringResource = "Create Apple Live Photo"
    static var description = IntentDescription(
        "Combine a still photo and a video clip (MP4 / MOV) into an Apple Live Photo."
    )
    static var openAppWhenRun: Bool = false

    @Parameter(title: "Cover Photo")
    var image: IntentFile

    @Parameter(title: "Video Clip (MP4 / MOV)")
    var video: IntentFile

    @Parameter(title: "Compatibility Mode (Transcode Audio)", default: true)
    var compatMode: Bool

    @Parameter(title: "Save to Photos", default: true)
    var saveToPhotos: Bool

    func perform() async throws -> some IntentResult & ReturnsValue<[IntentFile]> {
        let workDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("livmo_shortcut_\(UUID().uuidString)", isDirectory: true)
        let outDir = workDir.appendingPathComponent("out", isDirectory: true)
        try FileManager.default.createDirectory(at: workDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: workDir) }

        let imgName = image.filename.isEmpty ? "cover.jpg" : image.filename
        let vidName = video.filename.isEmpty ? "clip.mp4" : video.filename
        let imgIn = workDir.appendingPathComponent(imgName)
        let vidIn = workDir.appendingPathComponent(vidName)
        try image.data.write(to: imgIn, options: .atomic)
        try video.data.write(to: vidIn, options: .atomic)

        let pair = try buildLivePhotoPairNatively(
            imageURL: imgIn,
            videoURL: vidIn,
            outDir: outDir,
            stillImageTimeUs: 0
        )

        let imgURL = pair.imageURL
        let vidURL = pair.videoURL
        if saveToPhotos {
            try await PhotosGalleryService.saveLivePhotoToLibrary(
                imageURL: imgURL,
                videoURL: vidURL,
                assetId: pair.assetId,
                stillImageTimeUs: 0
            )
        }
        let imgType: UTType = imgURL.pathExtension.lowercased() == "heic" ? .heic : .jpeg
        return .result(value: [
            IntentFile(data: try Data(contentsOf: imgURL), filename: imgURL.lastPathComponent, type: imgType),
            IntentFile(data: try Data(contentsOf: vidURL), filename: vidURL.lastPathComponent, type: .quickTimeMovie),
        ])
    }
}

@available(iOS 16.0, *)
struct ExtractMotionVideoIntent: AppIntent {
    static var title: LocalizedStringResource = "Extract Motion Video"
    static var description = IntentDescription(
        "Losslessly extract the embedded MP4 video from Google, Huawei, vivo, or Samsung Motion Photos."
    )
    static var openAppWhenRun: Bool = false

    @Parameter(title: "Motion Photos")
    var files: [IntentFile]

    func perform() async throws -> some IntentResult & ReturnsValue<[IntentFile]> {
        guard !files.isEmpty else {
            return .result(value: [])
        }
        let workDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("livmo_shortcut_\(UUID().uuidString)", isDirectory: true)
        let outDir = workDir.appendingPathComponent("out", isDirectory: true)
        try FileManager.default.createDirectory(at: workDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: workDir) }

        var videos: [IntentFile] = []
        for (index, item) in files.enumerated() {
            let name = item.filename.isEmpty ? "motion_\(index).jpg" : item.filename
            let inURL = uniqueShortcutURL(in: workDir, filename: name)
            try item.data.write(to: inURL, options: .atomic)

            let stem = inURL.deletingPathExtension().lastPathComponent
            let outURL = uniqueShortcutURL(in: outDir, filename: "\(stem).mp4")
            _ = try extractMotionVideo(inputPath: inURL.path, outputPath: outURL.path)
            videos.append(IntentFile(data: try Data(contentsOf: outURL), filename: outURL.lastPathComponent, type: .mpeg4Movie))
        }
        return .result(value: videos)
    }
}

func buildLivePhotoPairNatively(
    imageURL: URL,
    videoURL: URL,
    outDir: URL,
    stillImageTimeUs: Int64
) throws -> (imageURL: URL, videoURL: URL, assetId: String) {
    let assetId = UUID().uuidString.uppercased()
    let stem = imageURL.deletingPathExtension().lastPathComponent
    let preferHeic = imageURL.pathExtension.lowercased() == "heic" || imageURL.pathExtension.lowercased() == "heif"
    let imgOut = try AppleMediaTranscoder.ensureLivePhotoStillImage(
        sourceURL: imageURL,
        workingDir: outDir,
        stem: stem,
        assetId: assetId,
        preferHeic: preferHeic
    )
    let vidOut = outDir.appendingPathComponent("\(stem).mov")
    try AppleMediaTranscoder.remuxLivePhotoMovNatively(
        inputURL: videoURL,
        outputURL: vidOut,
        assetId: assetId,
        stillImageTimeUs: stillImageTimeUs
    )
    return (imgOut, vidOut, assetId)
}

private func uniqueShortcutURL(in dir: URL, filename: String) -> URL {
    var dest = dir.appendingPathComponent(filename)
    if FileManager.default.fileExists(atPath: dest.path) {
        let stem = dest.deletingPathExtension().lastPathComponent
        let ext = dest.pathExtension
        let suffix = String(UUID().uuidString.prefix(5))
        dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem)_\(suffix)" : "\(stem)_\(suffix).\(ext)")
    }
    return dest
}

@available(iOS 16.0, *)
struct LivmoShortcutsProvider: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: ConvertMediaIntent(),
            phrases: [
                "用 \(.applicationName) 转换动态照片",
                "Convert motion photo in \(.applicationName)",
            ],
            shortTitle: "Convert Live/Motion",
            systemImageName: "arrow.triangle.2.circlepath"
        )
        AppShortcut(
            intent: PairToLivePhotoIntent(),
            phrases: [
                "用 \(.applicationName) 合成实况照片",
                "Create Live Photo in \(.applicationName)",
            ],
            shortTitle: "Create Live Photo",
            systemImageName: "livephoto"
        )
        AppShortcut(
            intent: ExtractMotionVideoIntent(),
            phrases: [
                "用 \(.applicationName) 提取动态视频",
                "Extract motion video in \(.applicationName)",
            ],
            shortTitle: "Extract Video",
            systemImageName: "film"
        )
    }
}
