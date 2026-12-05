import Photos
import SwiftUI
import UIKit

struct GalleryTabView: View {
    @EnvironmentObject private var store: LivmoStore
    let isRegularWidth: Bool
    let onInspectMobile: () -> Void

    private var selectedItems: [MediaTaskItem] {
        store.galleryItems.filter { $0.selected && $0.isConvertible }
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
                        let visibleSelectedCount = visibleConvertibleItems.filter(\.selected).count
                        HStack(spacing: 8) {
                            Text(L10n.gallerySelectionSummary(selected: visibleSelectedCount, total: visibleConvertibleItems.count))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                            Spacer()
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
                        }
                    }

                    StatusBannerBar()

                    if store.isScanningGallery && !store.isRefreshingGallery && !store.galleryItems.isEmpty {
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

                    galleryGridContainer

                    if !store.galleryItems.isEmpty || store.isProcessing || !store.recentGalleryOutputs.isEmpty {
                        LivmoConversionDock(
                            convertibleCount: selectedItems.count,
                            targetItems: selectedItems,
                            shareableURLs: store.recentGalleryOutputs,
                            showIdleHint: true,
                            onConvert: { store.convertSelectedGalleryItems() },
                            onCancel: { store.cancelConversion() }
                        )
                    }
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
            .padding(.vertical, 8)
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
            ScrollView {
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
                                    onToggleSelect: { store.toggleGallerySelection(item.id) },
                                    onInspect: {
                                        store.selectedItemID = item.id
                                        if !isRegularWidth { onInspectMobile() }
                                    }
                                )
                            }
                        }

                        Text(L10n.playbackTipIos)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12))
                    }
                    .padding(.bottom, 8)
                }
            }
            .refreshable {
                await store.refreshGallery()
            }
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
    let onToggleSelect: () -> Void
    let onInspect: () -> Void

    static func == (lhs: GalleryPhotoTile, rhs: GalleryPhotoTile) -> Bool {
        lhs.item == rhs.item
    }

    @State private var thumbnail: UIImage? = nil

    private var badgeTitle: String {
        if item.isHuaweiLive { return L10n.kindHuaweiLive }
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
                        selectionIndicator
                            .padding(6)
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
            .onTapGesture(perform: onToggleSelect)

            HStack(spacing: 4) {
                Button {
                    if item.status == .failed {
                        onInspect()
                    } else {
                        onToggleSelect()
                    }
                } label: {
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
            item.selected ? Color.livmoAccent.opacity(0.16) : Color(.secondarySystemGroupedBackground),
            in: RoundedRectangle(cornerRadius: 14)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 14)
                .strokeBorder(item.selected ? Color.livmoAccent : Color.clear, lineWidth: 2)
        )
        .clipShape(RoundedRectangle(cornerRadius: 14))
        .contextMenu {
            Button(action: onInspect) {
                Label(L10n.previewPlay, systemImage: "play.circle")
            }
            Button(action: onToggleSelect) {
                Label(
                    item.selected ? L10n.s("取消勾选", "Deselect") : L10n.s("勾选转换", "Select"),
                    systemImage: item.selected ? "xmark.circle" : "checkmark.circle"
                )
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
        if item.selected {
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

private enum PhotoThumbnailLoader {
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
