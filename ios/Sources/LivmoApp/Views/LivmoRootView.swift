import AVFoundation
import AVKit
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import SwiftUI
import UIKit

struct LivmoRootView: View {
    @EnvironmentObject private var store: LivmoStore
    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var showSettings = false
    @State private var showMobileInspector = false

    var body: some View {
        Group {
            if sizeClass == .regular {
                if #available(iOS 16.0, *) {
                    NavigationSplitView {
                        List(selection: Binding(
                            get: { store.activeTab },
                            set: { if let v = $0 { store.activeTab = v } }
                        )) {
                            Label(L10n.tabImport, systemImage: "square.and.arrow.down")
                                .tag(AppTab.import)
                            Label(L10n.tabGallery, systemImage: "photo.on.rectangle.angled")
                                .tag(AppTab.gallery)
                        }
                        .navigationTitle(L10n.appName)
                    } detail: {
                        tabDetailStack(tab: store.activeTab, isRegularWidth: true)
                    }
                } else {
                    NavigationView {
                        List {
                            Button {
                                store.activeTab = .import
                            } label: {
                                Label(L10n.tabImport, systemImage: "square.and.arrow.down")
                            }
                            Button {
                                store.activeTab = .gallery
                            } label: {
                                Label(L10n.tabGallery, systemImage: "photo.on.rectangle.angled")
                            }
                        }
                        .navigationTitle(L10n.appName)

                        tabDetailContent(tab: store.activeTab, isRegularWidth: true)
                    }
                }
            } else {
                TabView(selection: $store.activeTab) {
                    tabDetailStack(tab: .import, isRegularWidth: false)
                        .tabItem {
                            Label(L10n.tabImport, systemImage: "square.and.arrow.down")
                        }
                        .tag(AppTab.import)

                    tabDetailStack(tab: .gallery, isRegularWidth: false)
                        .tabItem {
                            Label(L10n.tabGallery, systemImage: "photo.on.rectangle.angled")
                        }
                        .tag(AppTab.gallery)
                }
            }
        }
        .tint(Color.livmoAccent)
        .preferredColorScheme(store.preferredColorScheme)
        .environment(\.locale, store.appLocale)
        .sheet(isPresented: $showSettings) {
            SettingsView()
                .environmentObject(store)
        }
        .sheet(isPresented: $showMobileInspector) {
            InspectorSheetView(
                item: store.selectedItem,
                onRetry: {
                    guard let item = store.selectedItem else { return }
                    store.retryItem(item.id, isGallery: item.assetIdentifier != nil)
                }
            )
        }
    }

    @ViewBuilder
    private func tabDetailStack(tab: AppTab, isRegularWidth: Bool) -> some View {
        LivmoNavigationContainer {
            tabDetailContent(tab: tab, isRegularWidth: isRegularWidth)
        }
    }

    @ViewBuilder
    private func tabDetailContent(tab: AppTab, isRegularWidth: Bool) -> some View {
        Group {
            if tab == .import {
                ImportTabView(
                    isRegularWidth: isRegularWidth,
                    onOpenSettings: openSettings,
                    onInspectMobile: { showMobileInspector = true }
                )
            } else {
                GalleryTabView(
                    isRegularWidth: isRegularWidth,
                    onOpenSettings: openSettings,
                    onInspectMobile: { showMobileInspector = true }
                )
            }
        }
        .navigationTitle(tab == .import ? L10n.tabImport : L10n.tabGallery)
        .navigationBarTitleDisplayMode(.inline)
        .modifier(
            RootToolbarModifier(
                isRegularWidth: isRegularWidth,
                showClearDone: tab == .import && store.importItems.contains(where: { $0.status == .done }),
                onClearDone: { store.clearCompletedImports() },
                onOpenSettings: openSettings
            )
        )
    }

    private func openSettings() {
        store.settingsMessage = nil
        store.refreshCacheSize()
        showSettings = true
    }
}

private struct RootToolbarModifier: ViewModifier {
    let isRegularWidth: Bool
    let showClearDone: Bool
    let onClearDone: () -> Void
    let onOpenSettings: () -> Void

    private var brandBadge: some View {
        HStack(spacing: 6) {
            if !isRegularWidth {
                Image(systemName: "photo.circle.fill")
                    .foregroundStyle(Color.livmoAccent)
            }
            if !isRegularWidth {
                Text(L10n.appName)
                    .font(.headline)
            }
        }
    }

    private var trailingContent: some View {
        HStack(spacing: 8) {
            if showClearDone {
                Button(L10n.clearDone, action: onClearDone)
            }
            Button(action: onOpenSettings) {
                Image(systemName: "gearshape")
            }
            .accessibilityLabel(L10n.settingsTitle)
        }
    }

    func body(content: Content) -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            content.toolbar {
                ToolbarItem(placement: .navigationBarLeading) {
                    brandBadge
                }
                .sharedBackgroundVisibility(.hidden)
                ToolbarItem(placement: .navigationBarTrailing) {
                    trailingContent
                }
            }
        } else {
            legacyToolbar(content)
        }
        #else
        legacyToolbar(content)
        #endif
    }

    private func legacyToolbar(_ content: Content) -> some View {
        content.toolbar {
            ToolbarItem(placement: .navigationBarLeading) {
                brandBadge
            }
            ToolbarItem(placement: .navigationBarTrailing) {
                trailingContent
            }
        }
    }
}

struct ActiveSettingsStrip: View {
    @EnvironmentObject private var store: LivmoStore
    let onTap: () -> Void

    var body: some View {
        VStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    Button {
                        store.compatMode.toggle()
                    } label: {
                        Text(store.compatMode ? L10n.activeModeCompat : L10n.activeModeLossless)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(store.compatMode ? .white : .primary)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(
                                store.compatMode ? Color.livmoAccent : Color(.tertiarySystemFill),
                                in: Capsule()
                            )
                    }
                    .buttonStyle(.plain)

                    Button {
                        store.autoSaveToGallery.toggle()
                    } label: {
                        Text(store.autoSaveToGallery ? L10n.activeSaveOn : L10n.activeSaveOff)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(store.autoSaveToGallery ? Color.livmoAccent : .secondary)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(
                                store.autoSaveToGallery ? Color.livmoAccent.opacity(0.16) : Color(.tertiarySystemFill),
                                in: Capsule()
                            )
                    }
                    .buttonStyle(.plain)

                    Spacer()

                    Button(action: onTap) {
                        Image(systemName: "slider.horizontal.3")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(Color.livmoAccent)
                            .padding(6)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(L10n.settingsTitle)
                }

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        targetChip(.auto, label: L10n.targetFormatAuto)
                        targetChip(.livePhoto, label: L10n.targetFormatLive)
                        targetChip(.motionPhoto, label: L10n.targetFormatMotion)
                        targetChip(.huaweiLive, label: L10n.targetFormatHuawei)
                        targetChip(.vivoLive, label: L10n.targetFormatVivo)
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .livmoGlassSurface(cornerRadius: 14, interactive: true)

            if let banner = store.statusBanner {
                HStack {
                    Image(systemName: "checkmark.circle.fill")
                        .foregroundStyle(Color.livmoAccent)
                    Text(banner)
                        .font(.footnote.weight(.medium))
                    Spacer()
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .background(Color.livmoAccent.opacity(0.12), in: RoundedRectangle(cornerRadius: 12))
            }
        }
    }

    private func targetChip(_ fmt: TargetFormat, label: String) -> some View {
        let selected = store.targetFormat == fmt
        return Button {
            store.targetFormat = fmt
        } label: {
            Text(label)
                .font(.caption.weight(.semibold))
                .foregroundStyle(selected ? .white : .secondary)
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(
                    selected ? Color.livmoAccent : Color(.tertiarySystemFill),
                    in: Capsule()
                )
        }
        .buttonStyle(.plain)
    }
}

struct InspectorPaneView: View {
    let item: MediaTaskItem?
    var onRetry: (() -> Void)? = nil
    @State private var showLegacyShare = false

    private func supportsDynamicPreview(_ item: MediaTaskItem) -> Bool {
        item.isMotionPhoto || item.isLivePhoto || item.pairedVideoURL != nil ||
            item.kind == .livePhotoVideo || item.kind == .video
    }

    var body: some View {
        if let item {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Text(item.displayName)
                        .font(.title3.bold())
                    HStack(spacing: 8) {
                        TagBadge(text: friendlyKindLabel(item))
                        if let fmt = item.imageFormat {
                            TagBadge(text: fmt.uppercased())
                        }
                    }

                    if supportsDynamicPreview(item) {
                        DynamicPreviewPlayerCard(item: item)
                    }

                    Divider()

                    MetaRowView(label: L10n.s("文件大小", "File Size"), value: formatByteCount(item.fileSize))
                    if let videoLen = item.videoLength {
                        MetaRowView(label: L10n.s("内嵌视频大小", "Embedded Video"), value: formatByteCount(videoLen))
                    }
                    if let pts = item.presentationTimestampUs {
                        MetaRowView(label: L10n.s("封面时间点", "Cover Frame"), value: "\(pts / 1000) ms")
                    }
                    if let paired = item.pairedVideoURL {
                        MetaRowView(label: L10n.s("配对视频", "Paired Video"), value: paired.lastPathComponent)
                    }
                    if let msg = item.message {
                        MetaRowView(label: L10n.s("状态说明", "Status"), value: msg)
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
                .navigationTitle(L10n.s("文件详情", "Details"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .navigationBarTrailing) {
                        Button(L10n.s("关闭", "Done")) { dismiss() }
                    }
                }
        }
    }
}

struct LivmoNavigationContainer<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        if #available(iOS 16.0, *) {
            NavigationStack {
                content()
            }
        } else {
            NavigationView {
                content()
            }
            .navigationViewStyle(.stack)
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

struct LivmoBatchActionBar: View {
    let convertibleCount: Int
    let isProcessing: Bool
    let convertDone: Int
    let convertTotal: Int
    let shareableURLs: [URL]
    let onConvert: () -> Void
    let onCancel: () -> Void

    @State private var showLegacyShareAll = false

    var body: some View {
        if isProcessing {
            VStack(spacing: 8) {
                ProgressView(value: Double(convertDone), total: Double(max(convertTotal, 1)))
                    .tint(Color.livmoAccent)
                HStack(spacing: 10) {
                    Text("\(L10n.convertNow) \(convertDone) / \(max(convertTotal, 1))")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(.secondary)
                    Spacer()
                    Button(role: .cancel, action: onCancel) {
                        Label(L10n.cancel, systemImage: "xmark.circle")
                            .font(.subheadline.weight(.medium))
                            .padding(.vertical, 6)
                            .padding(.horizontal, 12)
                    }
                    .livmoGlassButtonStyle()
                }
            }
            .padding(12)
            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 16))
        } else {
            HStack(spacing: 10) {
                if convertibleCount > 0 {
                    Button(action: onConvert) {
                        HStack(spacing: 8) {
                            Image(systemName: "play.fill")
                            Text("\(L10n.convertNow) (\(convertibleCount))")
                                .font(.body.weight(.semibold))
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                    }
                    .livmoGlassButtonStyle(prominent: true)
                }

                if !shareableURLs.isEmpty {
                    if #available(iOS 16.0, *) {
                        ShareLink(items: shareableURLs) {
                            Label(L10n.shareAllOutputs, systemImage: "square.and.arrow.up")
                                .font(.body.weight(.semibold))
                                .padding(.vertical, 10)
                                .padding(.horizontal, 14)
                        }
                        .livmoGlassButtonStyle()
                    } else {
                        Button {
                            showLegacyShareAll = true
                        } label: {
                            Label(L10n.shareAllOutputs, systemImage: "square.and.arrow.up")
                                .font(.body.weight(.semibold))
                                .padding(.vertical, 10)
                                .padding(.horizontal, 14)
                        }
                        .livmoGlassButtonStyle()
                        .sheet(isPresented: $showLegacyShareAll) {
                            LegacyShareSheet(items: shareableURLs)
                        }
                    }
                }
            }
        }
    }
}

private final class LoopingPlayerContainerView: UIView {
    override class var layerClass: AnyClass { AVPlayerLayer.self }

    var playerLayer: AVPlayerLayer {
        layer as! AVPlayerLayer
    }
}

private struct LoopingVideoSurface: UIViewRepresentable {
    let player: AVQueuePlayer

    func makeUIView(context: Context) -> LoopingPlayerContainerView {
        let view = LoopingPlayerContainerView()
        view.backgroundColor = .black
        view.isUserInteractionEnabled = false
        view.playerLayer.videoGravity = .resizeAspect
        view.playerLayer.player = player
        return view
    }

    func updateUIView(_ uiView: LoopingPlayerContainerView, context: Context) {
        if uiView.playerLayer.player !== player {
            uiView.playerLayer.player = player
        }
    }
}

struct DynamicPreviewPlayerCard: View {
    let item: MediaTaskItem

    @State private var player: AVQueuePlayer?
    @State private var looper: AVPlayerLooper?
    @State private var tempPreviewDir: URL?
    @State private var isLoading = false
    @State private var errorMessage: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let player {
                LoopingVideoSurface(player: player)
                    .frame(height: 220)
                    .background(Color.black)
                    .clipShape(RoundedRectangle(cornerRadius: 16))
                    .allowsHitTesting(false)

                HStack {
                    Spacer()
                    Button {
                        player.seek(to: .zero)
                        player.play()
                    } label: {
                        Label(L10n.previewReplay, systemImage: "arrow.counterclockwise")
                            .font(.caption.weight(.medium))
                            .padding(.vertical, 6)
                            .padding(.horizontal, 12)
                    }
                    .livmoGlassButtonStyle()
                }
            } else {
                Button {
                    loadAndPlay()
                } label: {
                    HStack(spacing: 8) {
                        if isLoading {
                            ProgressView()
                        } else {
                            Image(systemName: "play.circle.fill")
                                .font(.title3)
                                .foregroundStyle(Color.livmoAccent)
                        }
                        Text(L10n.previewPlay)
                            .font(.subheadline.weight(.medium))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                }
                .livmoGlassButtonStyle()
                .disabled(isLoading)
            }

            if let errorMessage {
                Text(errorMessage)
                    .font(.caption)
                    .foregroundStyle(.red)
            }
        }
        .onChange(of: item.id) { _ in
            cleanupPlayer()
        }
        .onDisappear {
            cleanupPlayer()
        }
    }

    private func cleanupPlayer() {
        player?.pause()
        looper?.disableLooping()
        looper = nil
        player = nil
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

        Task {
            do {
                let dir = FileManager.default.temporaryDirectory
                    .appendingPathComponent("livmo_preview_\(UUID().uuidString)", isDirectory: true)
                let playableURL = try await Self.resolvePlayableVideoURL(for: targetItem, workingDir: dir)
                await MainActor.run {
                    tempPreviewDir = dir
                    let templateItem = AVPlayerItem(url: playableURL)
                    let queuePlayer = AVQueuePlayer()
                    let playerLooper = AVPlayerLooper(player: queuePlayer, templateItem: templateItem)
                    player = queuePlayer
                    looper = playerLooper
                    isLoading = false
                    queuePlayer.play()
                }
            } catch {
                await MainActor.run {
                    isLoading = false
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

        if let assetID = item.assetIdentifier {
            let (exportedPrimary, exportedPaired) = try await PhotosGalleryService.exportAssetFiles(
                localIdentifier: assetID,
                workingDir: workingDir
            )
            if let exportedPaired {
                return exportedPaired
            }
            if let videoLen = item.videoLength, videoLen > 0 {
                let dest = workingDir.appendingPathComponent("preview.mp4")
                let videoOff = item.videoOffset
                return try await Task.detached(priority: .userInitiated) {
                    try extractEmbeddedVideo(
                        from: exportedPrimary,
                        videoOffset: videoOff,
                        videoLength: videoLen,
                        into: dest
                    )
                }.value
            }
            throw NSError(
                domain: "LivmoPreview",
                code: 2,
                userInfo: [NSLocalizedDescriptionKey: L10n.s("无法提取预览视频流", "Unable to extract preview video stream")]
            )
        }

        if let videoLen = item.videoLength, videoLen > 0, let primary = item.inputURL {
            let dest = workingDir.appendingPathComponent("preview.mp4")
            let videoOff = item.videoOffset
            return try await Task.detached(priority: .userInitiated) {
                try extractEmbeddedVideo(
                    from: primary,
                    videoOffset: videoOff,
                    videoLength: videoLen,
                    into: dest
                )
            }.value
        }

        throw NSError(
            domain: "LivmoPreview",
            code: 3,
            userInfo: [NSLocalizedDescriptionKey: L10n.s("无可播放的动态视频流", "No playable dynamic video stream found")]
        )
    }

    nonisolated private static func extractEmbeddedVideo(
        from sourceURL: URL,
        videoOffset: UInt64?,
        videoLength: UInt64,
        into destURL: URL
    ) throws -> URL {
        let attrs = try FileManager.default.attributesOfItem(atPath: sourceURL.path)
        guard let totalSize = (attrs[.size] as? NSNumber)?.uint64Value,
              videoLength > 0, totalSize > videoLength
        else {
            throw NSError(domain: "LivmoPreview", code: 1, userInfo: [NSLocalizedDescriptionKey: "Invalid embedded video offset"])
        }

        var resolvedOffset = videoOffset
        #if canImport(LivmoFFI)
        if resolvedOffset == nil {
            resolvedOffset = try? inspectFile(path: sourceURL.path).videoOffset
        }
        #endif
        let offset = resolvedOffset ?? (totalSize - videoLength)
        guard offset + videoLength <= totalSize else {
            throw NSError(domain: "LivmoPreview", code: 1, userInfo: [NSLocalizedDescriptionKey: "Invalid embedded video offset"])
        }

        let handle = try FileHandle(forReadingFrom: sourceURL)
        defer { try? handle.close() }
        try handle.seek(toOffset: offset)
        FileManager.default.createFile(atPath: destURL.path, contents: nil)
        let outHandle = try FileHandle(forWritingTo: destURL)
        defer { try? outHandle.close() }
        let chunkSize: UInt64 = 262_144
        var remaining = videoLength
        while remaining > 0 {
            let toRead = Int(min(chunkSize, remaining))
            let chunk = handle.readData(ofLength: toRead)
            if chunk.isEmpty { break }
            outHandle.write(chunk)
            remaining -= UInt64(chunk.count)
        }
        return destURL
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
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.caption)
                .foregroundStyle(.secondary)
            Text(value)
                .font(.subheadline.weight(.medium))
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

struct LivmoGlassContainer<Content: View>: View {
    let spacing: CGFloat
    @ViewBuilder let content: () -> Content

    init(spacing: CGFloat = 12, @ViewBuilder content: @escaping () -> Content) {
        self.spacing = spacing
        self.content = content
    }

    var body: some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            GlassEffectContainer(spacing: spacing) {
                content()
            }
        } else {
            content()
        }
        #else
        content()
        #endif
    }
}

extension View {
    @ViewBuilder
    func livmoGlassSurface(cornerRadius: CGFloat = 16, interactive: Bool = false) -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            if interactive {
                self.glassEffect(.regular.interactive(), in: .rect(cornerRadius: cornerRadius))
            } else {
                self.glassEffect(.regular, in: .rect(cornerRadius: cornerRadius))
            }
        } else {
            self.background(.regularMaterial, in: RoundedRectangle(cornerRadius: cornerRadius))
        }
        #else
        self.background(.regularMaterial, in: RoundedRectangle(cornerRadius: cornerRadius))
        #endif
    }

    @ViewBuilder
    func livmoGlassPill(selected: Bool) -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            self.glassEffect(
                selected ? .regular.tint(Color.livmoAccent).interactive() : .regular.interactive(),
                in: .capsule
            )
        } else {
            self.background(
                selected ? Color.livmoAccent : Color(.secondarySystemGroupedBackground),
                in: Capsule()
            )
        }
        #else
        self.background(
            selected ? Color.livmoAccent : Color(.secondarySystemGroupedBackground),
            in: Capsule()
        )
        #endif
    }

    @ViewBuilder
    func livmoGlassButtonStyle(prominent: Bool = false) -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            if prominent {
                self.buttonStyle(.glassProminent)
            } else {
                self.buttonStyle(.glass)
            }
        } else if prominent {
            self.buttonStyle(.borderedProminent)
        } else {
            self.buttonStyle(.bordered)
        }
        #else
        if prominent {
            self.buttonStyle(.borderedProminent)
        } else {
            self.buttonStyle(.bordered)
        }
        #endif
    }
}

extension Color {
    static let livmoAccent: Color = Color(
        UIColor(named: "AccentColor") ?? UIColor { trait in
            trait.userInterfaceStyle == .dark
                ? UIColor(red: 0.051, green: 0.580, blue: 0.408, alpha: 1.0)
                : UIColor(red: 0.031, green: 0.498, blue: 0.357, alpha: 1.0)
        }
    )
}
