import AVFoundation
import AVKit
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import SwiftUI
import UIKit


struct InspectorPaneView: View {
    @EnvironmentObject private var store: LivmoStore
    let item: MediaTaskItem?
    var onRetry: (() -> Void)? = nil
    @State private var showLegacyShare = false
    @State private var galleryDetails: GalleryAssetDetails?
    @State private var localHasHdrGainMap = false

    private static let creationFormatter: DateFormatter = {
        let df = DateFormatter()
        df.dateStyle = .medium
        df.timeStyle = .short
        return df
    }()

    private func supportsDynamicPreview(_ item: MediaTaskItem) -> Bool {
        item.isMotionPhoto || item.isLivePhoto || item.pairedVideoURL != nil ||
            item.pairedVideoIdentifier != nil ||
            item.kind == .livePhotoVideo || item.kind == .video
    }

    private var effectiveHasHdr: Bool {
        (galleryDetails?.hasHdrGainMap ?? false) || localHasHdrGainMap
    }

    private var hdrSupportedOnOS: Bool {
        if #available(iOS 18.0, *) { return true }
        return false
    }

    var body: some View {
        if let item {
            let resolvedFileSize = item.fileSize > 0 ? item.fileSize : (galleryDetails?.fileSize ?? 0)
            let resolvedVideoSize = item.videoLength ?? galleryDetails?.pairedVideoSize
            let resolvedPairedName = item.pairedVideoURL?.lastPathComponent ?? item.pairedVideoName ?? galleryDetails?.pairedVideoName

            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Text(item.displayName)
                        .font(.title3.bold())
                    HStack(spacing: 8) {
                        TagBadge(text: friendlyKindLabel(item))
                        if let fmt = item.imageFormat {
                            TagBadge(text: fmt.uppercased())
                        }
                        if effectiveHasHdr {
                            HdrTagBadge(supported: hdrSupportedOnOS)
                        }
                    }

                    if supportsDynamicPreview(item) {
                        DynamicPreviewPlayerCard(item: item)
                    }

                    Divider()

                    if resolvedFileSize > 0 {
                        MetaRowView(label: L10n.s("照片大小", "Photo Size"), value: formatByteCount(resolvedFileSize))
                    }
                    if let d = galleryDetails, d.pixelWidth > 0, d.pixelHeight > 0 {
                        MetaRowView(label: L10n.s("分辨率", "Resolution"), value: "\(d.pixelWidth) × \(d.pixelHeight)")
                    }
                    if effectiveHasHdr {
                        MetaRowView(
                            label: L10n.s("HDR 光影", "HDR GainMap"),
                            value: hdrSupportedOnOS
                                ? L10n.s("转换可保留", "Preserved on convert")
                                : L10n.s("当前系统将退回 SDR", "Falls back to SDR on iOS < 18")
                        )
                    }
                    if let videoLen = resolvedVideoSize, videoLen > 0 {
                        MetaRowView(
                            label: item.isMotionPhoto
                                ? L10n.s("内嵌视频大小", "Embedded Video")
                                : L10n.s("配对视频大小", "Paired Video Size"),
                            value: formatByteCount(videoLen)
                        )
                    }
                    if let pts = item.presentationTimestampUs {
                        MetaRowView(label: L10n.s("封面时间点", "Cover Frame"), value: "\(pts / 1000) ms")
                    }
                    if let pairedName = resolvedPairedName {
                        MetaRowView(label: L10n.s("配对视频", "Paired Video"), value: pairedName)
                    }
                    if let created = galleryDetails?.creationDate {
                        MetaRowView(label: L10n.s("拍摄时间", "Captured"), value: Self.creationFormatter.string(from: created))
                    }
                    if let msg = item.message {
                        MetaRowView(
                            label: L10n.s("状态说明", "Status"),
                            value: msg,
                            isError: item.status == .failed
                        )
                    }

                    if item.status == .failed, let onRetry {
                        Button(action: onRetry) {
                            Label(L10n.retry, systemImage: "arrow.clockwise")
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 6)
                        }
                        .livmoGlassButtonStyle()
                    }

                    if !item.outputURLs.isEmpty {
                        Divider()
                        Text(L10n.s("转换结果", "Output Files"))
                            .font(.headline)
                        ForEach(item.outputURLs, id: \.path) { url in
                            Text("• \(url.lastPathComponent)")
                                .font(.subheadline)
                                .foregroundStyle(Color.livmoAccent)
                        }
                        if #available(iOS 16.0, *) {
                            ShareLink(items: item.outputURLs) {
                                Label(L10n.shareOutput, systemImage: "square.and.arrow.up")
                                    .foregroundStyle(.white)
                                    .frame(maxWidth: .infinity)
                            }
                            .livmoGlassButtonStyle(prominent: true)
                        } else {
                            Button {
                                showLegacyShare = true
                            } label: {
                                Label(L10n.shareOutput, systemImage: "square.and.arrow.up")
                                    .foregroundStyle(.white)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 6)
                            }
                            .livmoGlassButtonStyle(prominent: true)
                            .sheet(isPresented: $showLegacyShare) {
                                LegacyShareSheet(items: item.outputURLs)
                            }
                        }
                    }
                }
                .padding(20)
            }
            .task(id: item.id) {
                galleryDetails = nil
                localHasHdrGainMap = false
                if let localId = item.assetIdentifier {
                    galleryDetails = await PhotosGalleryService.loadAssetDetails(localIdentifier: localId)
                } else if let url = item.inputURL {
                    let pairedURL = item.pairedVideoURL
                    let details = await Task.detached(priority: .utility) { () -> GalleryAssetDetails in
                        var width = 0
                        var height = 0
                        var created: Date? = nil
                        var hasHdr = false
                        let fileSize = ((try? FileManager.default.attributesOfItem(atPath: url.path)[.size]) as? NSNumber)?.uint64Value ?? 0
                        let pairedSize: UInt64? = pairedURL.flatMap { p in
                            ((try? FileManager.default.attributesOfItem(atPath: p.path)[.size]) as? NSNumber)?.uint64Value
                        }

                        if let source = CGImageSourceCreateWithURL(url as CFURL, nil) {
                            if let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] {
                                let rawW = (props[kCGImagePropertyPixelWidth] as? NSNumber)?.intValue ?? 0
                                let rawH = (props[kCGImagePropertyPixelHeight] as? NSNumber)?.intValue ?? 0
                                let orient = (props[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
                                if orient >= 5 && orient <= 8 {
                                    width = rawH
                                    height = rawW
                                } else {
                                    width = rawW
                                    height = rawH
                                }
                                if let exif = props[kCGImagePropertyExifDictionary] as? [CFString: Any],
                                   let dtStr = (exif[kCGImagePropertyExifDateTimeOriginal] as? String)
                                    ?? (exif[kCGImagePropertyExifDateTimeDigitized] as? String) {
                                    let df = DateFormatter()
                                    df.locale = Locale(identifier: "en_US_POSIX")
                                    df.dateFormat = "yyyy:MM:dd HH:mm:ss"
                                    created = df.date(from: dtStr)
                                }
                            }
                            if CGImageSourceCopyAuxiliaryDataInfoAtIndex(
                                source,
                                0,
                                kCGImageAuxiliaryDataTypeHDRGainMap
                            ) != nil {
                                hasHdr = true
                            }
                        }
                        if created == nil {
                            created = (try? FileManager.default.attributesOfItem(atPath: url.path)[.creationDate]) as? Date
                        }
                        if !hasHdr, let handle = try? FileHandle(forReadingFrom: url) {
                            defer { try? handle.close() }
                            if let head = try? handle.read(upToCount: 262_144) {
                                hasHdr = PhotosGalleryService.dataContainsHdrGainMapMarker(head)
                            }
                        }
                        return GalleryAssetDetails(
                            fileSize: fileSize,
                            pairedVideoSize: pairedSize,
                            pairedVideoName: pairedURL?.lastPathComponent,
                            pixelWidth: width,
                            pixelHeight: height,
                            creationDate: created,
                            hasHdrGainMap: hasHdr
                        )
                    }.value
                    galleryDetails = details
                    localHasHdrGainMap = details.hasHdrGainMap
                }
            }
        } else {
            VStack(spacing: 10) {
                Image(systemName: "doc.text.magnifyingglass")
                    .font(.largeTitle)
                    .foregroundStyle(.secondary)
                Text(L10n.inspectorEmpty)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .padding(24)
        }
    }

    private func friendlyKindLabel(_ item: MediaTaskItem) -> String {
        if item.isHuaweiLive { return L10n.kindHuaweiLive }
        if item.isVivoLivePair { return L10n.kindVivoLegacy }
        if item.isVivoLive { return L10n.kindVivoLive }
        if item.isMotionPhoto { return L10n.kindMotion }
        if item.isLivePhoto { return L10n.kindLive }
        if item.kind == .livePhotoVideo || item.kind == .video { return L10n.kindVideo }
        return L10n.kindStill
    }
}

struct InspectorSheetView: View {
    let item: MediaTaskItem?
    var onRetry: (() -> Void)? = nil
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        LivmoNavigationContainer {
            InspectorPaneView(item: item, onRetry: onRetry)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(.systemGroupedBackground).ignoresSafeArea())
                .navigationTitle(L10n.s("预览与详情", "Preview & Details"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .navigationBarTrailing) {
                        Button(L10n.s("关闭", "Done")) { dismiss() }
                    }
                }
        }
    }
}


struct LegacyShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_ uiViewController: UIActivityViewController, context: Context) {}
}

private final class LoopingPlayerContainerView: UIView {
    override class var layerClass: AnyClass { AVPlayerLayer.self }

    var playerLayer: AVPlayerLayer {
        layer as! AVPlayerLayer
    }
}

private struct LoopingVideoSurface: UIViewRepresentable {
    let player: AVPlayer
    let onReadyForDisplay: () -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onReadyForDisplay: onReadyForDisplay)
    }

    func makeUIView(context: Context) -> LoopingPlayerContainerView {
        let view = LoopingPlayerContainerView()
        view.backgroundColor = .clear
        view.isUserInteractionEnabled = false
        view.playerLayer.videoGravity = .resizeAspectFill
        view.playerLayer.player = player
        context.coordinator.observe(layer: view.playerLayer)
        return view
    }

    func updateUIView(_ uiView: LoopingPlayerContainerView, context: Context) {
        if uiView.playerLayer.player !== player {
            uiView.playerLayer.player = player
        }
        context.coordinator.onReadyForDisplay = onReadyForDisplay
        if uiView.playerLayer.isReadyForDisplay {
            DispatchQueue.main.async {
                onReadyForDisplay()
            }
        }
    }

    final class Coordinator: NSObject {
        var onReadyForDisplay: () -> Void
        private var readyObservation: NSKeyValueObservation?

        init(onReadyForDisplay: @escaping () -> Void) {
            self.onReadyForDisplay = onReadyForDisplay
        }

        func observe(layer: AVPlayerLayer) {
            readyObservation = layer.observe(\.isReadyForDisplay, options: [.initial, .new]) { [weak self] layer, _ in
                guard layer.isReadyForDisplay else { return }
                DispatchQueue.main.async {
                    self?.onReadyForDisplay()
                }
            }
        }

        deinit {
            readyObservation?.invalidate()
        }
    }
}

struct DynamicPreviewPlayerCard: View {
    let item: MediaTaskItem

    @State private var player: AVPlayer?
    @State private var endObserver: NSObjectProtocol?
    @State private var tempPreviewDir: URL?
    @State private var isLoading = false
    @State private var isVideoReady = false
    @State private var errorMessage: String?
    @State private var coverImage: UIImage?
    @State private var loadTask: Task<Void, Never>?

    private var previewAspectRatio: CGFloat {
        guard let coverImage, coverImage.size.height > 0 else { return 4.0 / 3.0 }
        let ratio = coverImage.size.width / coverImage.size.height
        return min(max(ratio, 0.68), 1.85)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ZStack {
                RoundedRectangle(cornerRadius: 16)
                    .fill(Color(.secondarySystemFill))

                if let coverImage {
                    Image(uiImage: coverImage)
                        .resizable()
                        .scaledToFill()
                }

                if let player {
                    LoopingVideoSurface(player: player) {
                        isVideoReady = true
                    }
                    .opacity(isVideoReady ? 1 : 0)
                    .animation(.easeInOut(duration: 0.16), value: isVideoReady)
                    .allowsHitTesting(false)
                }

                if player == nil || !isVideoReady {
                    Color.black.opacity(coverImage == nil ? 0.08 : 0.22)
                    VStack(spacing: 8) {
                        if isLoading || (player != nil && !isVideoReady) {
                            ProgressView()
                                .tint(.white)
                        } else {
                            Image(systemName: "play.circle.fill")
                                .font(.system(size: 40))
                                .foregroundStyle(.white)
                                .shadow(radius: 6)
                        }
                        if !isLoading && player == nil {
                            Text(L10n.s("点击或长按播放动态", "Tap or hold to play"))
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.white)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 4)
                                .background(.black.opacity(0.45), in: Capsule())
                        }
                    }
                }
            }
            .aspectRatio(previewAspectRatio, contentMode: .fit)
            .frame(maxHeight: 280)
            .clipShape(RoundedRectangle(cornerRadius: 16))
            .contentShape(RoundedRectangle(cornerRadius: 16))
            .frame(maxWidth: .infinity, alignment: .center)
            .onTapGesture {
                if player != nil || isLoading {
                    isLoading = false
                    cleanupPlayer()
                } else {
                    loadAndPlay()
                }
            }
            .onLongPressGesture(minimumDuration: 0.22) {
                if player == nil && !isLoading {
                    loadAndPlay()
                }
            }

            if let errorMessage {
                Text(errorMessage)
                    .font(.caption)
                    .foregroundStyle(.red)
            }
        }
        .task(id: item.id) {
            await loadCoverImage()
        }
        .onChange(of: item.id) { _ in
            cleanupPlayer()
        }
        .onDisappear {
            cleanupPlayer()
        }
    }

    private func loadCoverImage() async {
        coverImage = nil
        if let localId = item.assetIdentifier {
            if let cached = PhotoThumbnailLoader.cached(localIdentifier: localId) {
                coverImage = cached
            } else {
                coverImage = await PhotoThumbnailLoader.load(localIdentifier: localId)
            }
            return
        }
        guard let url = item.inputURL else { return }
        let thumb = await Task.detached(priority: .utility) { () -> UIImage? in
            guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else {
                return nil
            }
            let opts: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: 640,
            ]
            return CGImageSourceCreateThumbnailAtIndex(source, 0, opts as CFDictionary)
                .map { UIImage(cgImage: $0) }
        }.value
        coverImage = thumb
    }

    private func cleanupPlayer() {
        loadTask?.cancel()
        loadTask = nil
        isLoading = false
        player?.pause()
        if let obs = endObserver {
            NotificationCenter.default.removeObserver(obs)
            endObserver = nil
        }
        if player != nil {
            try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        }
        player = nil
        isVideoReady = false
        errorMessage = nil
        if let dir = tempPreviewDir {
            try? FileManager.default.removeItem(at: dir)
            tempPreviewDir = nil
        }
    }

    private func loadAndPlay() {
        guard !isLoading else { return }
        cleanupPlayer()
        isLoading = true
        let targetItem = item

        loadTask = Task {
            let dir = FileManager.default.temporaryDirectory
                .appendingPathComponent("livmo_preview_\(UUID().uuidString)", isDirectory: true)
            do {
                let rawPlayableURL = try await Self.resolvePlayableVideoURL(for: targetItem, workingDir: dir)
                if Task.isCancelled {
                    try? FileManager.default.removeItem(at: dir)
                    return
                }
                let playableURL = await Self.ensureLegacyIOSAudioPlayable(rawPlayableURL, workingDir: dir)
                if Task.isCancelled {
                    try? FileManager.default.removeItem(at: dir)
                    return
                }
                let asset = AVURLAsset(url: playableURL)
                let playable = (try? await asset.load(.isPlayable)) ?? true
                if Task.isCancelled {
                    try? FileManager.default.removeItem(at: dir)
                    return
                }
                if !playable {
                    throw NSError(
                        domain: "LivmoPreview",
                        code: 4,
                        userInfo: [NSLocalizedDescriptionKey: L10n.s("当前设备解码器不支持该内嵌视频流", "Embedded video codec is not playable on this device")]
                    )
                }

                await MainActor.run {
                    guard !Task.isCancelled else {
                        try? FileManager.default.removeItem(at: dir)
                        return
                    }
                    try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
                    try? AVAudioSession.sharedInstance().setActive(true)
                    tempPreviewDir = dir
                    let playerItem = AVPlayerItem(asset: asset)
                    let avPlayer = AVPlayer(playerItem: playerItem)
                    avPlayer.isMuted = false
                    avPlayer.volume = 1.0
                    avPlayer.actionAtItemEnd = .none
                    endObserver = NotificationCenter.default.addObserver(
                        forName: .AVPlayerItemDidPlayToEndTime,
                        object: playerItem,
                        queue: .main
                    ) { _ in
                        avPlayer.seek(to: .zero)
                        avPlayer.play()
                    }
                    player = avPlayer
                    isLoading = false
                    loadTask = nil
                    avPlayer.play()
                }
            } catch {
                try? FileManager.default.removeItem(at: dir)
                if Task.isCancelled { return }
                await MainActor.run {
                    isLoading = false
                    loadTask = nil
                    errorMessage = error.localizedDescription
                }
            }
        }
    }

    private static func resolvePlayableVideoURL(for item: MediaTaskItem, workingDir: URL) async throws -> URL {
        if let paired = item.pairedVideoURL, FileManager.default.fileExists(atPath: paired.path) {
            return paired
        }
        if (item.kind == .livePhotoVideo || item.kind == .video),
           let primary = item.inputURL,
           FileManager.default.fileExists(atPath: primary.path) {
            return primary
        }

        try FileManager.default.createDirectory(at: workingDir, withIntermediateDirectories: true)

        if let pairedID = item.pairedVideoIdentifier,
           let exportedPairedVideo = try await PhotosGalleryService.exportVideoFile(
               localIdentifier: pairedID,
               workingDir: workingDir
           ) {
            return exportedPairedVideo
        }

        if let assetID = item.assetIdentifier {
            let (exportedPrimary, exportedPaired) = try await PhotosGalleryService.exportAssetFiles(
                localIdentifier: assetID,
                workingDir: workingDir
            )
            if let exportedPaired {
                return exportedPaired
            }
            let dest = workingDir.appendingPathComponent("preview.mp4")
            return try await Task.detached(priority: .userInitiated) {
                try extractNormalizedPreviewVideo(from: exportedPrimary, into: dest)
            }.value
        }

        if let primary = item.inputURL, FileManager.default.fileExists(atPath: primary.path) {
            let dest = workingDir.appendingPathComponent("preview.mp4")
            return try await Task.detached(priority: .userInitiated) {
                try extractNormalizedPreviewVideo(from: primary, into: dest)
            }.value
        }

        throw NSError(
            domain: "LivmoPreview",
            code: 3,
            userInfo: [NSLocalizedDescriptionKey: L10n.s("无可播放的动态视频流", "No playable dynamic video stream found")]
        )
    }

    nonisolated private static func ensureLegacyIOSAudioPlayable(_ url: URL, workingDir: URL) async -> URL {
        guard ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 16,
              url.pathExtension.lowercased() == "mp4" else {
            return url
        }
        return await Task.detached(priority: .userInitiated) {
            try? FileManager.default.createDirectory(at: workingDir, withIntermediateDirectories: true)
            let movDest = workingDir.appendingPathComponent("preview_ios15.mov")
            try? FileManager.default.removeItem(at: movDest)
            if (try? AppleMediaTranscoder.remuxPreviewMov(inputURL: url, outputURL: movDest)) != nil,
               FileManager.default.fileExists(atPath: movDest.path) {
                return movDest
            }
            return url
        }.value
    }

    nonisolated private static func extractNormalizedPreviewVideo(
        from sourceURL: URL,
        into destURL: URL
    ) throws -> URL {
        // On iOS 15, CoreMedia's MP4 demuxer can silently drop Android `mp4a` v0 / HE-AAC audio tracks,
        // whereas QuickTime `.mov` with SoundSampleDescription v1 (`upgrade_mp4a_iso_to_qt`) plays reliably.
        if ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 16 {
            let movDir = destURL.deletingLastPathComponent().appendingPathComponent("qt_preview", isDirectory: true)
            try? FileManager.default.createDirectory(at: movDir, withIntermediateDirectories: true)
            if let liveOut = try? convertMotionToLive(
                inputPath: sourceURL.path,
                outputDir: movDir.path,
                overwrite: true,
                assetId: nil,
                mode: .lossless,
                transcoder: nil
            ) {
                let qtMovURL = URL(fileURLWithPath: liveOut.videoPath)
                let remuxedDest = destURL.deletingLastPathComponent().appendingPathComponent("preview_ios15.mov")
                try? FileManager.default.removeItem(at: remuxedDest)
                if (try? AppleMediaTranscoder.remuxPreviewMov(inputURL: qtMovURL, outputURL: remuxedDest)) != nil,
                   FileManager.default.fileExists(atPath: remuxedDest.path) {
                    return remuxedDest
                }
                if FileManager.default.fileExists(atPath: qtMovURL.path) {
                    return qtMovURL
                }
            }
        }
        _ = try extractMotionVideo(inputPath: sourceURL.path, outputPath: destURL.path)
        return destURL
    }
}

private struct HdrTagBadge: View {
    let supported: Bool
    var body: some View {
        Label("HDR", systemImage: "sun.max.fill")
            .font(.caption.weight(.semibold))
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(
                (supported ? Color.livmoAccent : Color.orange).opacity(0.14),
                in: Capsule()
            )
            .foregroundStyle(supported ? Color.livmoAccent : Color.orange)
    }
}

private struct TagBadge: View {
    let text: String
    var body: some View {
        Text(text)
            .font(.caption.weight(.semibold))
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(Color.livmoAccent.opacity(0.14), in: Capsule())
            .foregroundStyle(Color.livmoAccent)
    }
}

private struct MetaRowView: View {
    let label: String
    let value: String
    var isError: Bool = false

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.caption)
                .foregroundStyle(.secondary)
            Text(value)
                .font(.subheadline.weight(.medium))
                .foregroundStyle(isError ? Color.red : Color.primary)
        }
    }
}

func formatByteCount(_ bytes: UInt64) -> String {
    let kb = Double(bytes) / 1024.0
    if kb >= 1024.0 {
        return String(format: "%.2f MB", kb / 1024.0)
    }
    return "\(bytes / 1024) KB"
}

