import AppIntents
import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import UniformTypeIdentifiers

@available(iOS 16.0, *)
enum MotionTargetFormatAppEnum: String, AppEnum {
    case google
    case huawei
    case vivo

    static var typeDisplayRepresentation: TypeDisplayRepresentation = "Target Format"
    static var caseDisplayRepresentations: [MotionTargetFormatAppEnum: DisplayRepresentation] = [
        .google: "Google Motion Photo",
        .huawei: "Huawei Dynamic Photo",
        .vivo: "vivo Live Photo",
    ]
}

@available(iOS 16.0, *)
struct ConvertToLivePhotoIntent: AppIntent {
    static var title: LocalizedStringResource = "Convert to Live Photo"
    static var description = IntentDescription(
        "Convert Google Motion Photos into Apple Live Photo image + video pairs, optionally saving them directly to Photos."
    )
    static var openAppWhenRun: Bool = false

    @Parameter(title: "Motion Photos")
    var files: [IntentFile]

    @Parameter(title: "Compatibility Mode", default: true)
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

        let mode: FfiConvertMode = compatMode ? .compat : .lossless
        let transcoder: FfiTranscoder? = compatMode ? AppleMediaTranscoder() : nil
        var outputs: [IntentFile] = []

        for (index, item) in files.enumerated() {
            let name = item.filename.isEmpty ? "photo_\(index).jpg" : item.filename
            let inputURL = workDir.appendingPathComponent(name)
            try item.data.write(to: inputURL, options: .atomic)

            let report = try inspectFile(path: inputURL.path)
            guard report.kind == .motionPhoto else { continue }

            let res = try convertMotionToLive(
                inputPath: inputURL.path,
                outputDir: outDir.path,
                overwrite: true,
                assetId: nil,
                mode: mode,
                transcoder: transcoder
            )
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

            let imgData = try Data(contentsOf: imgURL)
            let vidData = try Data(contentsOf: vidURL)
            outputs.append(IntentFile(data: imgData, filename: imgURL.lastPathComponent, type: .jpeg))
            outputs.append(IntentFile(data: vidData, filename: vidURL.lastPathComponent, type: .quickTimeMovie))
        }

        return .result(value: outputs)
    }
}

@available(iOS 16.0, *)
struct ConvertToMotionPhotoIntent: AppIntent {
    static var title: LocalizedStringResource = "Convert to Motion Photo"
    static var description = IntentDescription(
        "Convert Apple Live Photo image + MOV pairs into Google Motion Photo JPEGs."
    )
    static var openAppWhenRun: Bool = false

    @Parameter(title: "Live Photo Files (Image + MOV)")
    var files: [IntentFile]

    @Parameter(title: "Target Format", default: .google)
    var targetFormat: MotionTargetFormatAppEnum

    @Parameter(title: "Compatibility Mode", default: true)
    var compatMode: Bool

    @Parameter(title: "Save to Photos", default: false)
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
        defer { try? FileManager.default.removeItem(at: workDir) }

        var savedInputs: [(URL, FfiInspectReport)] = []
        for (index, item) in files.enumerated() {
            let name = item.filename.isEmpty ? "item_\(index)" : item.filename
            let inputURL = workDir.appendingPathComponent(name)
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
        let fallbackVideo = savedInputs.first(where: {
            $0.1.kind == .livePhotoVideo || $0.1.kind == .video
        })?.0

        let mode: FfiConvertMode = compatMode ? .compat : .lossless
        let transcoder: FfiTranscoder? = compatMode ? AppleMediaTranscoder() : nil
        var outputs: [IntentFile] = []

        for (url, report) in savedInputs {
            let videoPath: String?
            if report.kind == .motionPhoto {
                videoPath = nil
            } else if report.kind == .livePhotoImage || report.kind == .stillImage {
                let stem = url.deletingPathExtension().lastPathComponent.lowercased()
                let pairedVideo = videoByStem[stem] ?? (savedInputs.count == 2 ? fallbackVideo : nil)
                guard let videoURL = pairedVideo else { continue }
                videoPath = videoURL.path
            } else {
                continue
            }

            let res: FfiMotionPhotoOutput
            switch targetFormat {
            case .google:
                res = try convertLiveToMotion(
                    imagePath: url.path,
                    videoPath: videoPath,
                    outputDir: outDir.path,
                    overwrite: true,
                    mode: mode,
                    transcoder: transcoder
                )
            case .huawei:
                res = try convertToHuaweiLive(
                    imagePath: url.path,
                    videoPath: videoPath,
                    outputDir: outDir.path,
                    overwrite: true,
                    mode: mode,
                    transcoder: transcoder
                )
            case .vivo:
                res = try convertToVivoLive(
                    imagePath: url.path,
                    videoPath: videoPath,
                    outputDir: outDir.path,
                    overwrite: true,
                    mode: mode,
                    transcoder: transcoder
                )
            }
            let outURL = URL(fileURLWithPath: res.outputPath)
            if saveToPhotos {
                try await PhotosGalleryService.saveMotionPhotoToLibrary(imageURL: outURL)
            }
            let outData = try Data(contentsOf: outURL)
            outputs.append(IntentFile(data: outData, filename: outURL.lastPathComponent, type: .jpeg))
        }

        return .result(value: outputs)
    }
}

@available(iOS 16.0, *)
struct LivmoShortcutsProvider: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: ConvertToLivePhotoIntent(),
            phrases: [
                "Convert to Live Photo in \(.applicationName)",
                "用 \(.applicationName) 转为实况照片"
            ],
            shortTitle: "Convert to Live Photo",
            systemImageName: "livephoto"
        )
        AppShortcut(
            intent: ConvertToMotionPhotoIntent(),
            phrases: [
                "Convert to Motion Photo in \(.applicationName)",
                "用 \(.applicationName) 转为动态照片"
            ],
            shortTitle: "Convert to Motion Photo",
            systemImageName: "photo.on.rectangle.angled"
        )
    }
}
