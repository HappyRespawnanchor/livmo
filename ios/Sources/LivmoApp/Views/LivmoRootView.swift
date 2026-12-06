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
                            Label(L10n.tabGallery, systemImage: "photo.on.rectangle.angled")
                                .tag(AppTab.gallery)
                            Label(L10n.tabImport, systemImage: "square.and.arrow.down")
                                .tag(AppTab.import)
                        }
                        .navigationTitle(L10n.appName)
                    } detail: {
                        tabDetailStack(tab: store.activeTab, isRegularWidth: true)
                    }
                } else {
                    NavigationView {
                        List {
                            Button {
                                store.activeTab = .gallery
                            } label: {
                                Label(L10n.tabGallery, systemImage: "photo.on.rectangle.angled")
                            }
                            Button {
                                store.activeTab = .import
                            } label: {
                                Label(L10n.tabImport, systemImage: "square.and.arrow.down")
                            }
                        }
                        .navigationTitle(L10n.appName)

                        tabDetailContent(tab: store.activeTab, isRegularWidth: true)
                    }
                }
            } else {
                TabView(selection: $store.activeTab) {
                    tabDetailStack(tab: .gallery, isRegularWidth: false)
                        .tabItem {
                            Label(L10n.tabGallery, systemImage: "photo.on.rectangle.angled")
                        }
                        .tag(AppTab.gallery)

                    tabDetailStack(tab: .import, isRegularWidth: false)
                        .tabItem {
                            Label(L10n.tabImport, systemImage: "square.and.arrow.down")
                        }
                        .tag(AppTab.import)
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
                    onInspectMobile: { showMobileInspector = true }
                )
            } else {
                GalleryTabView(
                    isRegularWidth: isRegularWidth,
                    onInspectMobile: { showMobileInspector = true }
                )
            }
        }
        .navigationTitle(tab == .import ? L10n.tabImport : L10n.tabGallery)
        .navigationBarTitleDisplayMode(.inline)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(.systemGroupedBackground).ignoresSafeArea())
        .modifier(
            RootToolbarModifier(
                isRegularWidth: isRegularWidth,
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
    let onOpenSettings: () -> Void

    private var brandBadge: some View {
        HStack(spacing: 6) {
            if !isRegularWidth {
                LivmoMarkView(size: 20)
                    .foregroundStyle(Color.livmoAccent)
                Text(L10n.appName)
                    .font(.headline)
            }
        }
    }

    private var trailingContent: some View {
        Button(action: onOpenSettings) {
            Image(systemName: "gearshape")
        }
        .accessibilityLabel(L10n.settingsTitle)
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

struct StatusBannerBar: View {
    @EnvironmentObject private var store: LivmoStore

    var body: some View {
        if let banner = store.statusBanner {
            let isErr = store.statusBannerIsError
            HStack(spacing: 8) {
                Image(systemName: isErr ? "exclamationmark.triangle.fill" : "checkmark.circle.fill")
                    .foregroundStyle(isErr ? Color.orange : Color.livmoAccent)
                Text(banner)
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(.primary)
                    .lineLimit(3)
                Spacer(minLength: 4)
                if !store.lastFailedItemIDs.isEmpty && !store.isProcessing {
                    Button {
                        store.retryFailedItems()
                    } label: {
                        Text(L10n.s("重试失败项", "Retry failed"))
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(Color.orange, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                if !store.lastConvertedOriginalAssetIDs.isEmpty && !store.isProcessing {
                    Button {
                        store.deleteConvertedOriginals()
                    } label: {
                        Text(L10n.s("清理原图", "Delete originals"))
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(isErr ? Color.primary : Color.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(
                                isErr ? Color(.secondarySystemFill) : Color.livmoAccent,
                                in: Capsule()
                            )
                    }
                    .buttonStyle(.plain)
                }
                Button {
                    store.dismissStatusBanner()
                } label: {
                    Image(systemName: "xmark")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(.secondary)
                        .padding(4)
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .background(
                (isErr ? Color.orange : Color.livmoAccent).opacity(0.14),
                in: RoundedRectangle(cornerRadius: 12)
            )
        }
    }
}

struct LivmoConversionDock: View {
    @EnvironmentObject private var store: LivmoStore
    let convertibleCount: Int
    let targetItems: [MediaTaskItem]
    let shareableURLs: [URL]
    let showIdleHint: Bool
    let onConvert: () -> Void
    let onCancel: () -> Void

    @State private var showLegacyShareAll = false

    private var resolvedTargetLabel: String {
        store.resolvedConvertLabel(for: targetItems)
    }

    var body: some View {
        VStack(spacing: 10) {
            // Output Configuration Row: explicit dropdown menu so it can NEVER be mistaken for a filter bar
            HStack(spacing: 8) {
                Menu {
                    ForEach(TargetFormat.allCases) { fmt in
                        Button {
                            store.targetFormat = fmt
                        } label: {
                            if store.targetFormat == fmt {
                                Label(fmt.shortLabel, systemImage: "checkmark")
                            } else {
                                Text(fmt.shortLabel)
                            }
                        }
                    }
                } label: {
                    HStack(spacing: 5) {
                        Text(L10n.outputLabel)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        Text(store.targetFormat.shortLabel)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(Color.livmoAccent)
                            .lineLimit(1)
                        Image(systemName: "chevron.up.chevron.down")
                            .font(.system(size: 10, weight: .bold))
                            .foregroundStyle(Color.livmoAccent)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(Color.livmoAccent.opacity(0.14), in: Capsule())
                }
                .tint(.primary)

                Spacer(minLength: 2)

                Button {
                    store.compatMode.toggle()
                } label: {
                    Text(store.compatMode ? L10n.activeModeCompat : L10n.activeModeLossless)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(store.compatMode ? Color.livmoAccent : .secondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 5)
                        .background(
                            store.compatMode ? Color.livmoAccent.opacity(0.14) : Color(.tertiarySystemFill),
                            in: Capsule()
                        )
                }
                .buttonStyle(.plain)

                Button {
                    store.autoSaveToGallery.toggle()
                } label: {
                    Text(store.autoSaveToGallery ? L10n.activeSaveOn : L10n.activeSaveOff)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(store.autoSaveToGallery ? Color.livmoAccent : .secondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 5)
                        .background(
                            store.autoSaveToGallery ? Color.livmoAccent.opacity(0.14) : Color(.tertiarySystemFill),
                            in: Capsule()
                        )
                }
                .buttonStyle(.plain)
            }

            if store.isProcessing {
                VStack(spacing: 8) {
                    ProgressView(value: Double(store.convertDone), total: Double(max(store.convertTotal, 1)))
                        .tint(Color.livmoAccent)
                    HStack(spacing: 10) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("\(L10n.convertNow) \(store.convertDone) / \(max(store.convertTotal, 1))")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.secondary)
                            if let stageText = store.convertStageText {
                                Text(stageText)
                                    .font(.caption)
                                    .foregroundStyle(Color.livmoAccent)
                                    .lineLimit(1)
                            }
                        }
                        Spacer()
                        Button(role: .cancel, action: onCancel) {
                            Label(L10n.cancel, systemImage: "xmark.circle")
                                .font(.subheadline.weight(.medium))
                                .padding(.vertical, 5)
                                .padding(.horizontal, 10)
                        }
                        .livmoGlassButtonStyle()
                    }
                }
            } else if convertibleCount > 0 || !shareableURLs.isEmpty {
                let allMatchTarget = !targetItems.isEmpty && targetItems.allSatisfy { $0.alreadyMatchesTarget(store.targetFormat) }
                HStack(spacing: 10) {
                    if convertibleCount > 0 {
                        Button(action: onConvert) {
                            HStack(spacing: 6) {
                                Image(systemName: allMatchTarget ? "checkmark.circle" : "arrow.triangle.2.circlepath")
                                    .font(.subheadline.weight(.bold))
                                Text(
                                    allMatchTarget
                                        ? L10n.s("已是目标格式（无需转换）", "Already \(resolvedTargetLabel)")
                                        : L10n.convertButtonTitle(targetLabel: resolvedTargetLabel, count: convertibleCount)
                                )
                                .font(.subheadline.weight(.semibold))
                                .lineLimit(1)
                            }
                            .foregroundStyle(allMatchTarget ? Color.secondary : Color.white)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 8)
                        }
                        .livmoGlassButtonStyle(prominent: !allMatchTarget)
                        .disabled(allMatchTarget)
                    }

                    if !shareableURLs.isEmpty {
                        shareAllButton
                    }
                }
            } else if showIdleHint {
                Text(L10n.selectHintForConvert)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.bottom, 2)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .livmoGlassSurface(cornerRadius: 20, interactive: true)
        .shadow(color: .black.opacity(0.14), radius: 14, x: 0, y: 6)
    }

    @ViewBuilder
    private var shareAllButton: some View {
        let title = "\(L10n.shareAllOutputs) (\(shareableURLs.count))"
        if #available(iOS 16.0, *) {
            ShareLink(items: shareableURLs) {
                Label(title, systemImage: "square.and.arrow.up")
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: convertibleCount == 0 ? .infinity : nil)
                    .padding(.vertical, 8)
                    .padding(.horizontal, 12)
            }
            .livmoGlassButtonStyle()
        } else {
            Button {
                showLegacyShareAll = true
            } label: {
                Label(title, systemImage: "square.and.arrow.up")
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: convertibleCount == 0 ? .infinity : nil)
                    .padding(.vertical, 8)
                    .padding(.horizontal, 12)
            }
            .livmoGlassButtonStyle()
            .sheet(isPresented: $showLegacyShareAll) {
                LegacyShareSheet(items: shareableURLs)
            }
        }
    }
}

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

        Task {
            let dir = FileManager.default.temporaryDirectory
                .appendingPathComponent("livmo_preview_\(UUID().uuidString)", isDirectory: true)
            do {
                let rawPlayableURL = try await Self.resolvePlayableVideoURL(for: targetItem, workingDir: dir)
                let playableURL = await Self.ensureLegacyIOSAudioPlayable(rawPlayableURL, workingDir: dir)
                let asset = AVURLAsset(url: playableURL)
                let playable = (try? await asset.load(.isPlayable)) ?? true
                if !playable {
                    throw NSError(
                        domain: "LivmoPreview",
                        code: 4,
                        userInfo: [NSLocalizedDescriptionKey: L10n.s("当前设备解码器不支持该内嵌视频流", "Embedded video codec is not playable on this device")]
                    )
                }

                try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
                try? AVAudioSession.sharedInstance().setActive(true)

                await MainActor.run {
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
                    avPlayer.play()
                }
            } catch {
                try? FileManager.default.removeItem(at: dir)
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
        } else {
            self.buttonStyle(LivmoFallbackButtonStyle(prominent: prominent))
        }
        #else
        self.buttonStyle(LivmoFallbackButtonStyle(prominent: prominent))
        #endif
    }
}

private struct LivmoFallbackButtonStyle: ButtonStyle {
    let prominent: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(
                prominent ? Color.livmoAccent : Color(.tertiarySystemFill),
                in: Capsule()
            )
            .contentShape(Capsule())
            .opacity(configuration.isPressed ? 0.78 : 1.0)
            .scaleEffect(configuration.isPressed ? 0.98 : 1.0)
            .animation(.easeOut(duration: 0.14), value: configuration.isPressed)
    }
}

struct LivmoMarkView: View {
    var size: CGFloat = 24

    var body: some View {
        Canvas { context, canvasSize in
            let s = min(canvasSize.width, canvasSize.height) / 512.0
            let center = CGPoint(x: canvasSize.width / 2.0, y: canvasSize.height / 2.0)

            var t = CGAffineTransform.identity
            t = t.translatedBy(x: center.x, y: center.y)
            t = t.scaledBy(x: s * 1.16, y: s * 1.16)
            t = t.translatedBy(x: -256, y: -256)

            let arcStroke = StrokeStyle(lineWidth: 26 * s * 1.16, lineCap: .round, lineJoin: .round)
            let frameStroke = StrokeStyle(lineWidth: 18 * s * 1.16, lineCap: .round, lineJoin: .round)

            func drawOrbital(rotated180: Bool) {
                var tx = t
                if rotated180 {
                    tx = tx.translatedBy(x: 256, y: 256).rotated(by: .pi).translatedBy(x: -256, y: -256)
                }
                var arc = Path()
                arc.addArc(
                    center: CGPoint(x: 256, y: 256),
                    radius: 148,
                    startAngle: .degrees(-144.8),
                    endAngle: .degrees(-22.2),
                    clockwise: false
                )
                context.stroke(arc.applying(tx), with: .foreground, style: arcStroke)

                var arrow = Path()
                arrow.move(to: CGPoint(x: 363, y: 184))
                arrow.addLine(to: CGPoint(x: 393, y: 200))
                arrow.addLine(to: CGPoint(x: 404, y: 168))
                context.stroke(arrow.applying(tx), with: .foreground, style: arcStroke)
            }

            drawOrbital(rotated180: false)
            drawOrbital(rotated180: true)

            let frameRect = CGRect(x: 180, y: 180, width: 152, height: 152)
            let framePath = Path(roundedRect: frameRect, cornerRadius: 34)
            context.stroke(framePath.applying(t), with: .foreground, style: frameStroke)

            let sunPath = Path(ellipseIn: CGRect(x: 271, y: 209, width: 30, height: 30))
            context.fill(sunPath.applying(t), with: .foreground)

            var ridge = Path()
            ridge.move(to: CGPoint(x: 209, y: 292))
            ridge.addLine(to: CGPoint(x: 240, y: 255))
            ridge.addQuadCurve(to: CGPoint(x: 255, y: 255), control: CGPoint(x: 247.5, y: 249))
            ridge.addLine(to: CGPoint(x: 270, y: 273))
            ridge.addLine(to: CGPoint(x: 281, y: 261))
            ridge.addQuadCurve(to: CGPoint(x: 295, y: 262), control: CGPoint(x: 288, y: 256))
            ridge.addLine(to: CGPoint(x: 303, y: 272))
            context.stroke(ridge.applying(t), with: .foreground, style: frameStroke)
        }
        .frame(width: size, height: size)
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
