import Photos
import SwiftUI
import UIKit

struct GalleryTabView: View {
    @EnvironmentObject private var store: LivmoStore
    let isRegularWidth: Bool
    let onInspectMobile: () -> Void

    @State private var tileGlobalFrames: [String: CGRect] = [:]

    private var selectedItems: [MediaTaskItem] {
        store.galleryItems.filter { $0.selected && $0.isConvertible }
    }

    private var focusedConvertibleItem: MediaTaskItem? {
        guard !store.isGallerySelectionMode else { return nil }
        return store.selectedItem.flatMap { $0.isConvertible ? $0 : nil }
    }

    private var dockTargetItems: [MediaTaskItem] {
        store.isGallerySelectionMode ? selectedItems : (focusedConvertibleItem.map { [$0] } ?? [])
    }

    private var visibleConvertibleItems: [MediaTaskItem] {
        store.currentList.filter(\.isConvertible)
    }

    private var allPreferredSelected: Bool {
        guard !visibleConvertibleItems.isEmpty else { return false }
        let fmt = store.targetFormat
        let preferred = visibleConvertibleItems.filter { !$0.alreadyMatchesTarget(fmt) }
        let pool = preferred.isEmpty ? visibleConvertibleItems : preferred
        return pool.allSatisfy(\.selected)
    }

    private var showFloatingDock: Bool {
        store.isGallerySelectionMode || focusedConvertibleItem != nil || store.isProcessing || !store.recentGalleryOutputs.isEmpty
    }

    var body: some View {
        if !store.hasGalleryPermission {
            permissionCard
        } else {
            HStack(spacing: 16) {
                VStack(spacing: 10) {
                    if store.isLimitedGalleryAccess {
                        partialAccessBanner
                    }

                    filterChipsBar

                    if !visibleConvertibleItems.isEmpty {
                        selectionHeaderBar
                    }

                    StatusBannerBar()

                    if store.isScanningGallery && !store.galleryItems.isEmpty && (!store.isRefreshingGallery || ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 16) {
                        HStack(spacing: 8) {
                            ProgressView()
                                .scaleEffect(0.8)
                            Text(store.scanProgressText ?? L10n.galleryScanning)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                            Spacer()
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12))
                    }

                    ZStack(alignment: .bottom) {
                        galleryGridContainer

                        if showFloatingDock {
                            LivmoConversionDock(
                                convertibleCount: dockTargetItems.count,
                                targetItems: dockTargetItems,
                                shareableURLs: store.recentGalleryOutputs,
                                showIdleHint: store.isGallerySelectionMode && selectedItems.isEmpty,
                                onConvert: {
                                    if store.isGallerySelectionMode {
                                        store.convertSelectedGalleryItems()
                                    } else if let focused = focusedConvertibleItem {
                                        store.retryItem(focused.id, isGallery: true)
                                    }
                                },
                                onCancel: { store.cancelConversion() }
                            )
                            .padding(.horizontal, 2)
                            .padding(.bottom, 6)
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                        }
                    }
                    .animation(.spring(response: 0.28, dampingFraction: 0.86), value: showFloatingDock)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                if isRegularWidth {
                    InspectorPaneView(
                        item: store.selectedItem,
                        onRetry: {
                            if let id = store.selectedItem?.id {
                                store.retryItem(id, isGallery: true)
                            }
                        }
                    )
                    .frame(maxWidth: 380, maxHeight: .infinity)
                    .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 24))
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
        }
    }

    private var selectionHeaderBar: some View {
        let visibleSelectedCount = visibleConvertibleItems.filter(\.selected).count
        return HStack(spacing: 8) {
            Text(
                L10n.gallerySelectionSummary(
                    selected: visibleSelectedCount,
                    total: visibleConvertibleItems.count,
                    isSelecting: store.isGallerySelectionMode
                )
            )
            .font(.caption)
            .foregroundStyle(.secondary)
            .lineLimit(1)

            Spacer(minLength: 4)

            if store.isGallerySelectionMode {
                Button {
                    store.toggleSelectAllCurrentGallery()
                } label: {
                    Label(
                        allPreferredSelected ? L10n.deselectAll : L10n.selectAll,
                        systemImage: allPreferredSelected ? "xmark.circle" : "checklist"
                    )
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(Color.livmoAccent)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(Color.livmoAccent.opacity(0.12), in: Capsule())
                }
                .buttonStyle(.plain)

                Button {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        store.setGallerySelectionMode(false)
                    }
                } label: {
                    Text(L10n.doneAction)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 5)
                        .background(Color.livmoAccent, in: Capsule())
                }
                .buttonStyle(.plain)
            } else {
                Button {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        store.setGallerySelectionMode(true)
                    }
                } label: {
                    Label(L10n.selectMode, systemImage: "checkmark.circle")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(Color.livmoAccent)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 5)
                        .background(Color.livmoAccent.opacity(0.12), in: Capsule())
                }
                .buttonStyle(.plain)
            }
        }
    }

    private var permissionCard: some View {
        ScrollView {
            VStack(spacing: 16) {
                ZStack {
                    Circle()
                        .fill(Color.livmoAccent.opacity(0.16))
                        .frame(width: 68, height: 68)
                    Image(systemName: "photo.on.rectangle.angled")
                        .font(.system(size: 30, weight: .semibold))
                        .foregroundStyle(Color.livmoAccent)
                }
                Text(L10n.galleryPermTitle)
                    .font(.title3.bold())
                    .multilineTextAlignment(.center)
                Text(store.isGalleryPermissionDenied ? L10n.galleryDeniedDesc : L10n.galleryPermDesc)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                Button {
                    store.requestGalleryAccessAndScan()
                } label: {
                    Text(store.isGalleryPermissionDenied ? L10n.openSystemSettings : L10n.galleryGrantScan)
                        .foregroundStyle(.white)
                        .font(.body.weight(.semibold))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                }
                .livmoGlassButtonStyle(prominent: true)

                Button(L10n.galleryGoImport) {
                    store.activeTab = .import
                }
                .font(.subheadline.weight(.medium))
            }
            .padding(24)
            .frame(maxWidth: 520)
            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 24))
            .padding(24)
            .frame(maxWidth: .infinity)
        }
    }

    private var partialAccessBanner: some View {
        HStack(spacing: 10) {
            Image(systemName: "photo.on.rectangle")
                .foregroundStyle(Color.livmoAccent)
            Text(L10n.partialAccessHint)
                .font(.caption.weight(.medium))
                .foregroundStyle(.secondary)
                .lineLimit(2)
            Spacer(minLength: 4)
            Button {
                store.presentLimitedLibraryPicker()
            } label: {
                Label(L10n.addMorePhotos, systemImage: "plus")
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
            }
            .livmoGlassButtonStyle(prominent: false)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12))
    }

    private var filterChipsBar: some View {
        let allCount = store.galleryItems.count
        let liveCount = store.galleryItems.filter(\.isLivePhoto).count
        let googleCount = store.galleryItems.filter(\.isGoogleMotion).count
        let huaweiCount = store.galleryItems.filter(\.isHuaweiLive).count
        let vivoCount = store.galleryItems.filter(\.isVivoLive).count

        return ScrollView(.horizontal, showsIndicators: false) {
            LivmoGlassContainer(spacing: 8) {
                HStack(spacing: 8) {
                    FilterPill(
                        title: "\(L10n.filterAll) (\(allCount))",
                        selected: store.galleryFilter == .all
                    ) { store.galleryFilter = .all }

                    FilterPill(
                        title: "\(L10n.filterLive) (\(liveCount))",
                        selected: store.galleryFilter == .liveOnly
                    ) { store.galleryFilter = .liveOnly }

                    FilterPill(
                        title: "\(L10n.filterGoogleMotion) (\(googleCount))",
                        selected: store.galleryFilter == .googleMotion
                    ) { store.galleryFilter = .googleMotion }

                    FilterPill(
                        title: "\(L10n.filterHuawei) (\(huaweiCount))",
                        selected: store.galleryFilter == .huaweiLive
                    ) { store.galleryFilter = .huaweiLive }

                    FilterPill(
                        title: "\(L10n.filterVivo) (\(vivoCount))",
                        selected: store.galleryFilter == .vivoLive
                    ) { store.galleryFilter = .vivoLive }
                }
            }
        }
    }

    @ViewBuilder
    private var galleryGridContainer: some View {
        if store.isScanningGallery && store.galleryItems.isEmpty {
            VStack(spacing: 12) {
                ProgressView()
                Text(store.scanProgressText ?? L10n.galleryScanning)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 20))
        } else {
            galleryScrollView
        }
    }

    @ViewBuilder
    private var galleryScrollView: some View {
        let scroll = ScrollView {
            if #unavailable(iOS 16.0) {
                LegacyScrollViewRefreshBridge(
                    isRefreshing: store.isRefreshingGallery,
                    onRefresh: { await store.refreshGallery() }
                )
                .frame(width: 0, height: 0)
            }
            if store.currentList.isEmpty {
                    VStack(spacing: 14) {
                        Text(L10n.galleryEmptyResult)
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                        Text(L10n.playbackTipIos)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                        if store.isLimitedGalleryAccess {
                            Button {
                                store.presentLimitedLibraryPicker()
                            } label: {
                                Label(L10n.addMorePhotos, systemImage: "plus")
                                    .font(.subheadline.weight(.semibold))
                            }
                            .livmoGlassButtonStyle(prominent: false)
                        }
                    }
                    .padding(32)
                    .frame(maxWidth: .infinity, minHeight: 240)
                    .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 20))
                } else {
                    VStack(spacing: 12) {
                        LazyVGrid(
                            columns: [GridItem(.adaptive(minimum: 148), spacing: 10)],
                            spacing: 10
                        ) {
                            ForEach(store.currentList) { item in
                                GalleryPhotoTile(
                                    item: item,
                                    isSelectionMode: store.isGallerySelectionMode,
                                    isFocused: !store.isGallerySelectionMode && store.selectedItemID == item.id,
                                    onPrimaryTap: {
                                        if store.isGallerySelectionMode {
                                            store.toggleGallerySelection(item.id)
                                        } else {
                                            withAnimation(.easeInOut(duration: 0.18)) {
                                                store.selectedItemID = (store.selectedItemID == item.id) ? nil : item.id
                                            }
                                        }
                                    },
                                    onInspect: {
                                        store.selectedItemID = item.id
                                        if !isRegularWidth { onInspectMobile() }
                                    },
                                    onStartSelectionWithItem: {
                                        store.setGallerySelectionMode(true)
                                        store.toggleGallerySelection(item.id)
                                    }
                                )
                                .background {
                                    if store.isGallerySelectionMode {
                                        GeometryReader { geo in
                                            Color.clear.preference(
                                                key: GalleryTileGlobalFrameKey.self,
                                                value: [item.id: geo.frame(in: .global)]
                                            )
                                        }
                                    }
                                }
                            }
                        }
                        .onPreferenceChange(GalleryTileGlobalFrameKey.self) { frames in
                            if store.isGallerySelectionMode {
                                tileGlobalFrames = frames
                            }
                        }
                        .background(
                            ScrollViewSwipeSelectBridge(
                                isEnabled: store.isGallerySelectionMode,
                                visibleIds: store.currentList.map(\.id),
                                tileGlobalFrames: tileGlobalFrames,
                                snapshotSelection: {
                                    Dictionary(uniqueKeysWithValues: store.currentList.map { ($0.id, $0.selected) })
                                },
                                onRangeSelect: { anchorId, currentId, targetSelected, baseline in
                                    store.applyGalleryRangeSelection(
                                        visibleIds: store.currentList.map(\.id),
                                        anchorId: anchorId,
                                        currentId: currentId,
                                        targetSelected: targetSelected,
                                        baseline: baseline
                                    )
                                }
                            )
                            .frame(width: 0, height: 0)
                        )

                        Text(L10n.playbackTipIos)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12))
                    }
                    .padding(.bottom, showFloatingDock ? 142 : 16)
                }
            }
        if #available(iOS 16.0, *) {
            scroll.refreshable {
                await store.refreshGallery()
            }
        } else {
            scroll
        }
    }
}

private struct LegacyScrollViewRefreshBridge: UIViewRepresentable {
    let isRefreshing: Bool
    let onRefresh: @MainActor () async -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onRefresh: onRefresh)
    }

    func makeUIView(context: Context) -> UIView {
        let v = UIView(frame: .zero)
        v.isUserInteractionEnabled = false
        return v
    }

    func updateUIView(_ uiView: UIView, context: Context) {
        context.coordinator.onRefresh = onRefresh
        DispatchQueue.main.async {
            guard let scrollView = findEnclosingScrollView(from: uiView) else { return }
            context.coordinator.attach(to: scrollView)
            context.coordinator.syncRefreshingState(isRefreshing)
        }
    }

    private func findEnclosingScrollView(from view: UIView) -> UIScrollView? {
        var cur: UIView? = view.superview
        while let v = cur {
            if let sv = v as? UIScrollView { return sv }
            cur = v.superview
        }
        return nil
    }

    final class Coordinator: NSObject {
        var onRefresh: @MainActor () async -> Void
        private weak var attachedScrollView: UIScrollView?
        private weak var refreshControl: UIRefreshControl?

        init(onRefresh: @escaping @MainActor () async -> Void) {
            self.onRefresh = onRefresh
        }

        func attach(to scrollView: UIScrollView) {
            guard attachedScrollView !== scrollView else { return }
            attachedScrollView = scrollView
            scrollView.alwaysBounceVertical = true
            let rc = UIRefreshControl()
            rc.addTarget(self, action: #selector(handleRefresh(_:)), for: .valueChanged)
            scrollView.refreshControl = rc
            refreshControl = rc
        }

        func syncRefreshingState(_ isRefreshing: Bool) {
            guard let rc = refreshControl else { return }
            if !isRefreshing && rc.isRefreshing {
                rc.endRefreshing()
            }
        }

        @objc private func handleRefresh(_ sender: UIRefreshControl) {
            Task { @MainActor in
                await onRefresh()
                sender.endRefreshing()
            }
        }
    }
}

private struct GalleryTileGlobalFrameKey: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}

/// Attaches a `UIPanGestureRecognizer` directly onto the ancestor `UIScrollView`.
/// `gestureRecognizerShouldBegin` returns `true` ONLY when `isEnabled` is true AND the pan starts horizontally,
/// so vertical scrolling and tile taps have zero latency or interference, while horizontal-start drags
/// can sweep across multiple rows and columns just like Apple Photos.
private struct ScrollViewSwipeSelectBridge: UIViewRepresentable {
    let isEnabled: Bool
    let visibleIds: [String]
    let tileGlobalFrames: [String: CGRect]
    let snapshotSelection: () -> [String: Bool]
    let onRangeSelect: (String, String, Bool, [String: Bool]) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator()
    }

    func makeUIView(context: Context) -> UIView {
        let v = UIView(frame: .zero)
        v.isUserInteractionEnabled = false
        return v
    }

    func updateUIView(_ uiView: UIView, context: Context) {
        let coord = context.coordinator
        coord.isEnabled = isEnabled
        coord.visibleIds = visibleIds
        coord.tileGlobalFrames = tileGlobalFrames
        coord.snapshotSelection = snapshotSelection
        coord.onRangeSelect = onRangeSelect
        DispatchQueue.main.async {
            coord.attachIfNeeded(from: uiView)
        }
    }

    static func dismantleUIView(_ uiView: UIView, coordinator: Coordinator) {
        coordinator.detach()
    }

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        var isEnabled: Bool = false
        var visibleIds: [String] = []
        var tileGlobalFrames: [String: CGRect] = [:]
        var snapshotSelection: (() -> [String: Bool])?
        var onRangeSelect: ((String, String, Bool, [String: Bool]) -> Void)?

        private weak var attachedScrollView: UIScrollView?
        private var panRecognizer: UIPanGestureRecognizer?

        private var anchorId: String?
        private var targetSelected: Bool = true
        private var baseline: [String: Bool] = [:]

        deinit {
            if let existing = panRecognizer, let oldSv = attachedScrollView {
                DispatchQueue.main.async {
                    oldSv.removeGestureRecognizer(existing)
                }
            }
        }

        func detach() {
            if let existing = panRecognizer, let oldSv = attachedScrollView {
                oldSv.removeGestureRecognizer(existing)
            }
            panRecognizer = nil
            attachedScrollView = nil
            anchorId = nil
            baseline = [:]
        }

        func attachIfNeeded(from view: UIView) {
            guard view.window != nil else { return }
            var cursor: UIView? = view.superview
            while let current = cursor {
                if let sv = current as? UIScrollView {
                    if attachedScrollView !== sv {
                        if let existing = panRecognizer, let oldSv = attachedScrollView {
                            oldSv.removeGestureRecognizer(existing)
                        }
                        let pan = UIPanGestureRecognizer(target: self, action: #selector(handlePan(_:)))
                        pan.delegate = self
                        pan.cancelsTouchesInView = true
                        sv.addGestureRecognizer(pan)
                        sv.panGestureRecognizer.require(toFail: pan)
                        attachedScrollView = sv
                        panRecognizer = pan
                    }
                    return
                }
                cursor = current.superview
            }
        }

        func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
            guard isEnabled,
                  let pan = gestureRecognizer as? UIPanGestureRecognizer,
                  let sv = attachedScrollView
            else { return false }
            let vel = pan.velocity(in: sv)
            guard abs(vel.x) > abs(vel.y) * 1.15 && abs(vel.x) > 12 else { return false }
            let globalPt = pan.location(in: sv.window)
            return hitTestTileId(at: globalPt) != nil
        }

        func gestureRecognizer(
            _ gestureRecognizer: UIGestureRecognizer,
            shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
        ) -> Bool {
            false
        }

        @objc private func handlePan(_ pan: UIPanGestureRecognizer) {
            guard let sv = attachedScrollView else { return }
            let globalPt = pan.location(in: sv.window)

            switch pan.state {
            case .began:
                guard let hit = hitTestTileId(at: globalPt) else { return }
                let snap = snapshotSelection?() ?? [:]
                anchorId = hit
                baseline = snap
                targetSelected = !(snap[hit] ?? false)
                onRangeSelect?(hit, hit, targetSelected, snap)
            case .changed:
                guard let anchor = anchorId, let hit = hitTestTileId(at: globalPt) else { return }
                onRangeSelect?(anchor, hit, targetSelected, baseline)
            case .ended, .cancelled, .failed:
                anchorId = nil
                baseline = [:]
            default:
                break
            }
        }

        private func hitTestTileId(at globalPoint: CGPoint) -> String? {
            if let direct = tileGlobalFrames.first(where: { $0.value.contains(globalPoint) })?.key {
                return direct
            }
            // Fallback to nearest tile within 24pt so dragging across grid spacing feels seamless
            var bestId: String?
            var bestDist = CGFloat.greatestFiniteMagnitude
            for (id, rect) in tileGlobalFrames {
                let dx = max(rect.minX - globalPoint.x, 0, globalPoint.x - rect.maxX)
                let dy = max(rect.minY - globalPoint.y, 0, globalPoint.y - rect.maxY)
                let dist = hypot(dx, dy)
                if dist < 24 && dist < bestDist {
                    bestDist = dist
                    bestId = id
                }
            }
            return bestId
        }
    }
}

private struct FilterPill: View {
    let title: String
    let selected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.footnote.weight(.medium))
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .livmoGlassPill(selected: selected)
                .foregroundStyle(selected ? Color.white : Color.primary)
        }
        .buttonStyle(.plain)
    }
}

private struct GalleryPhotoTile: View, Equatable {
    let item: MediaTaskItem
    let isSelectionMode: Bool
    let isFocused: Bool
    let onPrimaryTap: () -> Void
    let onInspect: () -> Void
    let onStartSelectionWithItem: () -> Void

    static func == (lhs: GalleryPhotoTile, rhs: GalleryPhotoTile) -> Bool {
        lhs.item == rhs.item && lhs.isSelectionMode == rhs.isSelectionMode && lhs.isFocused == rhs.isFocused
    }

    @State private var thumbnail: UIImage? = nil

    private var badgeTitle: String {
        if item.isHuaweiLive { return L10n.kindHuaweiLive }
        if item.isVivoLivePair { return L10n.kindVivoLegacy }
        if item.isVivoLive { return L10n.kindVivoLive }
        if item.isMotionPhoto { return L10n.kindMotion }
        return L10n.kindLive
    }

    var body: some View {
        VStack(spacing: 0) {
            ZStack(alignment: .topLeading) {
                Color(.tertiarySystemGroupedBackground)
                    .aspectRatio(1, contentMode: .fit)
                    .overlay {
                        if let thumbnail {
                            Image(uiImage: thumbnail)
                                .resizable()
                                .scaledToFill()
                        } else {
                            Image(systemName: item.isMotionPhoto ? "film" : "photo")
                                .font(.title2)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .clipped()

                Text(badgeTitle)
                    .font(.caption2.weight(.semibold))
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .livmoGlassSurface(cornerRadius: 6)
                    .padding(6)

                VStack {
                    HStack {
                        Spacer()
                        if isSelectionMode || item.selected || isFocused {
                            selectionIndicator
                                .padding(6)
                        }
                    }
                    Spacer()
                    if item.status == .done && !item.selected {
                        HStack {
                            Spacer()
                            Text(L10n.s("已转", "Done"))
                                .font(.system(size: 10, weight: .bold))
                                .foregroundStyle(.white)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 2)
                                .background(Color.livmoAccent.opacity(0.88), in: Capsule())
                                .padding(6)
                        }
                    } else if item.status == .converting {
                        HStack {
                            Spacer()
                            ProgressView()
                                .scaleEffect(0.75)
                                .padding(5)
                                .background(.ultraThinMaterial, in: Circle())
                                .padding(6)
                        }
                    }
                }
            }
            .contentShape(Rectangle())
            .onTapGesture(perform: onPrimaryTap)

            HStack(spacing: 4) {
                Button(action: onPrimaryTap) {
                    Text(item.message ?? item.displayName)
                        .font(.caption)
                        .foregroundStyle(item.status == .failed ? Color.red : Color.primary)
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(.plain)

                Button(action: onInspect) {
                    Image(systemName: item.status == .failed ? "exclamationmark.circle.fill" : "play.circle.fill")
                        .font(.system(size: 18))
                        .foregroundStyle(item.status == .failed ? Color.red : Color.livmoAccent)
                        .frame(width: 30, height: 28)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(L10n.previewPlay)
            }
            .padding(.leading, 8)
            .padding(.trailing, 4)
            .padding(.vertical, 4)
        }
        .background(
            (item.selected || isFocused) ? Color.livmoAccent.opacity(0.16) : Color(.secondarySystemGroupedBackground),
            in: RoundedRectangle(cornerRadius: 14)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 14)
                .strokeBorder((item.selected || isFocused) ? Color.livmoAccent : Color.clear, lineWidth: 2)
        )
        .clipShape(RoundedRectangle(cornerRadius: 14))
        .contextMenu {
            Button(action: onInspect) {
                Label(L10n.previewPlay, systemImage: "play.circle")
            }
            if isSelectionMode {
                Button(action: onPrimaryTap) {
                    Label(
                        item.selected ? L10n.s("取消勾选", "Deselect") : L10n.s("勾选转换", "Select"),
                        systemImage: item.selected ? "xmark.circle" : "checkmark.circle"
                    )
                }
            } else {
                Button(action: onStartSelectionWithItem) {
                    Label(L10n.s("多选转换", "Select for Conversion"), systemImage: "checkmark.circle")
                }
            }
        }
        .task(id: item.assetIdentifier) {
            guard thumbnail == nil, let localId = item.assetIdentifier else { return }
            if let cached = PhotoThumbnailLoader.cached(localIdentifier: localId) {
                thumbnail = cached
                return
            }
            thumbnail = await PhotoThumbnailLoader.load(localIdentifier: localId)
        }
    }

    @ViewBuilder
    private var selectionIndicator: some View {
        if item.selected || isFocused {
            Image(systemName: "checkmark.circle.fill")
                .font(.title3)
                .foregroundStyle(Color.livmoAccent)
                .background(Color.white, in: Circle())
        } else {
            Circle()
                .strokeBorder(Color.white.opacity(0.85), lineWidth: 1.6)
                .background(Color.black.opacity(0.22), in: Circle())
                .frame(width: 22, height: 22)
        }
    }
}

enum PhotoThumbnailLoader {
    private static let manager = PHCachingImageManager()
    private static let memCache: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 400
        return c
    }()

    static func cached(localIdentifier: String) -> UIImage? {
        memCache.object(forKey: localIdentifier as NSString)
    }

    static func load(localIdentifier: String) async -> UIImage? {
        if let hit = memCache.object(forKey: localIdentifier as NSString) {
            return hit
        }

        return await Task.detached(priority: .utility) { () -> UIImage? in
            let assets = PHAsset.fetchAssets(withLocalIdentifiers: [localIdentifier], options: nil)
            guard let asset = assets.firstObject else { return nil }

            let state = RequestState()
            return await withTaskCancellationHandler {
                await withCheckedContinuation { (continuation: CheckedContinuation<UIImage?, Never>) in
                    let opts = PHImageRequestOptions()
                    opts.deliveryMode = .opportunistic
                    opts.isNetworkAccessAllowed = false
                    opts.resizeMode = .fast

                    let reqId = manager.requestImage(
                        for: asset,
                        targetSize: CGSize(width: 280, height: 280),
                        contentMode: .aspectFill,
                        options: opts
                    ) { image, info in
                        let isDegraded = (info?[PHImageResultIsDegradedKey] as? Bool) ?? false
                        let isCancelled = (info?[PHImageCancelledKey] as? Bool) ?? false
                        let hasError = info?[PHImageErrorKey] != nil
                        if isDegraded && !isCancelled && !hasError {
                            return
                        }
                        if let image {
                            memCache.setObject(image, forKey: localIdentifier as NSString)
                        }
                        state.resumeOnce(continuation, with: image)
                    }
                    state.setRequestId(reqId, manager: manager)
                }
            } onCancel: {
                state.cancel(manager: manager)
            }
        }.value
    }

    private final class RequestState: @unchecked Sendable {
        private let lock = NSLock()
        private var resumed = false
        private var cancelled = false
        private var requestId: PHImageRequestID = PHInvalidImageRequestID

        func setRequestId(_ id: PHImageRequestID, manager: PHImageManager) {
            lock.lock()
            requestId = id
            let shouldCancel = cancelled && !resumed
            lock.unlock()
            if shouldCancel && id != PHInvalidImageRequestID {
                manager.cancelImageRequest(id)
            }
        }

        func cancel(manager: PHImageManager) {
            lock.lock()
            cancelled = true
            let id = requestId
            let alreadyResumed = resumed
            lock.unlock()
            if !alreadyResumed && id != PHInvalidImageRequestID {
                manager.cancelImageRequest(id)
            }
        }

        func resumeOnce(_ continuation: CheckedContinuation<UIImage?, Never>, with image: UIImage?) {
            lock.lock()
            if resumed {
                lock.unlock()
                return
            }
            resumed = true
            lock.unlock()
            continuation.resume(returning: image)
        }
    }
}
