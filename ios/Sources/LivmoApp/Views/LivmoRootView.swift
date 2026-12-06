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
