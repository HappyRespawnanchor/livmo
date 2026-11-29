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
            InspectorSheetView(item: store.selectedItem)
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
            Button(action: onTap) {
                HStack(spacing: 10) {
                    Image(systemName: "slider.horizontal.3")
                        .foregroundStyle(Color.livmoAccent)
                    let modeText = store.compatMode ? L10n.activeModeCompat : L10n.activeModeLossless
                    let saveText = store.autoSaveToGallery ? L10n.activeSaveOn : L10n.activeSaveOff
                    Text("\(modeText) · \(saveText)")
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .livmoGlassSurface(cornerRadius: 14, interactive: true)
            }
            .buttonStyle(.plain)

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
}

struct InspectorPaneView: View {
    let item: MediaTaskItem?
    @State private var showLegacyShare = false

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
        if item.isMotionPhoto { return L10n.kindMotion }
        if item.isLivePhoto { return L10n.kindLive }
        if item.kind == .livePhotoVideo || item.kind == .video { return L10n.kindVideo }
        return L10n.kindStill
    }
}

struct InspectorSheetView: View {
    let item: MediaTaskItem?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        LivmoNavigationContainer {
            InspectorPaneView(item: item)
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

private struct LegacyShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_ uiViewController: UIActivityViewController, context: Context) {}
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
