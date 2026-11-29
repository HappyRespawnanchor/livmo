import Photos
import SwiftUI
import UIKit

struct GalleryTabView: View {
    @EnvironmentObject private var store: LivmoStore
    let isRegularWidth: Bool
    let onOpenSettings: () -> Void
    let onInspectMobile: () -> Void

    @State private var tileFrames: [String: CGRect] = [:]
    @State private var dragTargetSelected: Bool? = nil
    @State private var dragVisitedIDs: Set<String> = []

    private var selectedConvertibleCount: Int {
        store.galleryItems.filter { $0.selected && $0.isConvertible && $0.status != .done }.count
    }

    private var visibleConvertibleItems: [MediaTaskItem] {
        store.currentList.filter { $0.isConvertible && $0.status != .done }
    }

    private var allVisibleSelected: Bool {
        !visibleConvertibleItems.isEmpty && visibleConvertibleItems.allSatisfy(\.selected)
    }

    var body: some View {
        if !store.hasGalleryPermission {
            permissionCard
        } else {
            HStack(spacing: 16) {
                VStack(spacing: 10) {
                    ActiveSettingsStrip(onTap: onOpenSettings)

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
                                    allVisibleSelected ? L10n.deselectAll : L10n.selectAll,
                                    systemImage: allVisibleSelected ? "xmark.circle" : "checklist"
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

                    if store.isScanningGallery && !store.isRefreshingGallery && !store.galleryItems.isEmpty {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(store.scanProgressText ?? L10n.galleryScanning)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                            ProgressView()
                                .progressViewStyle(.linear)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12))
                    }

                    galleryGridContainer

                    if selectedConvertibleCount > 0 || store.isProcessing {
                        Button {
                            store.convertSelectedGalleryItems()
                        } label: {
                            HStack(spacing: 8) {
                                if store.isProcessing {
                                    ProgressView()
                                        .tint(.white)
                                } else {
                                    Image(systemName: "play.fill")
                                }
                                Text("\(L10n.convertNow) (\(selectedConvertibleCount))")
                                    .font(.body.weight(.semibold))
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 10)
                        }
                        .livmoGlassButtonStyle(prominent: true)
                        .disabled(selectedConvertibleCount == 0 || store.isProcessing)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                if isRegularWidth {
                    InspectorPaneView(item: store.selectedItem)
                        .frame(maxWidth: 380, maxHeight: .infinity)
                        .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 24))
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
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
                .font(.footnote.weight(.medium))
                .foregroundStyle(.secondary)
            Spacer()
            Button {
                store.presentLimitedLibraryPicker()
            } label: {
                Label(L10n.addMorePhotos, systemImage: "plus")
                    .font(.footnote.weight(.semibold))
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
        ScrollView(.horizontal, showsIndicators: false) {
            LivmoGlassContainer(spacing: 8) {
                HStack(spacing: 8) {
                    FilterPill(
                        title: "\(L10n.filterAll) (\(store.galleryItems.count))",
                        selected: store.galleryFilter == .all
                    ) { store.galleryFilter = .all }

                    FilterPill(
                        title: "\(L10n.filterMotion) (\(store.galleryItems.filter(\.isMotionPhoto).count))",
                        selected: store.galleryFilter == .motionOnly
                    ) { store.galleryFilter = .motionOnly }

                    FilterPill(
                        title: "\(L10n.filterLive) (\(store.galleryItems.filter(\.isLivePhoto).count))",
                        selected: store.galleryFilter == .liveOnly
                    ) { store.galleryFilter = .liveOnly }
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
                    .frame(maxWidth: .infinity, minHeight: 260)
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
                                .background(
                                    GeometryReader { geo in
                                        Color.clear.preference(
                                            key: GalleryTileFramePreferenceKey.self,
                                            value: [item.id: geo.frame(in: .named("iosGalleryGrid"))]
                                        )
                                    }
                                )
                            }
                        }
                        .coordinateSpace(name: "iosGalleryGrid")
                        .onPreferenceChange(GalleryTileFramePreferenceKey.self) { frames in
                            tileFrames = frames
                        }
                        .simultaneousGesture(
                            LongPressGesture(minimumDuration: 0.25)
                                .sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: .named("iosGalleryGrid")))
                                .onChanged { value in
                                    guard case .second(true, let drag?) = value else { return }
                                    if let hitID = tileFrames.first(where: { $0.value.contains(drag.location) })?.key {
                                        if dragTargetSelected == nil {
                                            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                                            let current = store.currentList.first(where: { $0.id == hitID })?.selected ?? false
                                            dragTargetSelected = !current
                                        }
                                        if let target = dragTargetSelected, !dragVisitedIDs.contains(hitID) {
                                            dragVisitedIDs.insert(hitID)
                                            store.setGalleryItemSelected(hitID, selected: target)
                                        }
                                    }
                                }
                                .onEnded { _ in
                                    dragTargetSelected = nil
                                    dragVisitedIDs.removeAll()
                                }
                        )

                        Text(L10n.playbackTipIos)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12))
                    }
                    .padding(.bottom, 12)
                }
            }
            .refreshable {
                await store.refreshGallery()
            }
        }
    }
}

private struct GalleryTileFramePreferenceKey: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}

private struct FilterPill: View {
    let title: String
    let selected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.subheadline.weight(.medium))
                .padding(.horizontal, 14)
                .padding(.vertical, 7)
                .livmoGlassPill(selected: selected)
                .foregroundStyle(selected ? Color.white : Color.primary)
        }
        .buttonStyle(.plain)
    }
}

private struct GalleryPhotoTile: View {
    let item: MediaTaskItem
    let onToggleSelect: () -> Void
    let onInspect: () -> Void

    @State private var thumbnail: UIImage? = nil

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

                Text(item.isMotionPhoto ? L10n.kindMotion : L10n.kindLive)
                    .font(.caption2.weight(.semibold))
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .livmoGlassSurface(cornerRadius: 6)
                    .padding(6)

                if item.status == .done || item.selected {
                    VStack {
                        HStack {
                            Spacer()
                            Image(systemName: "checkmark.circle.fill")
                                .font(.title3)
                                .foregroundStyle(Color.livmoAccent)
                                .background(Color.white, in: Circle())
                                .padding(6)
                        }
                        Spacer()
                    }
                }
            }
            .contentShape(Rectangle())
            .onTapGesture(perform: onToggleSelect)

            HStack(spacing: 6) {
                Text(item.message ?? item.displayName)
                    .font(.caption)
                    .lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button(action: onInspect) {
                    Image(systemName: "info.circle")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 7)
        }
        .background(
            item.selected ? Color.livmoAccent.opacity(0.16) : Color(.secondarySystemGroupedBackground),
            in: RoundedRectangle(cornerRadius: 14)
        )
        .clipShape(RoundedRectangle(cornerRadius: 14))
        .task(id: item.assetIdentifier) {
            guard thumbnail == nil, let localId = item.assetIdentifier else { return }
            thumbnail = await PhotoThumbnailLoader.load(localIdentifier: localId)
        }
    }
}

private enum PhotoThumbnailLoader {
    private static let manager = PHCachingImageManager()

    static func load(localIdentifier: String) async -> UIImage? {
        let assets = PHAsset.fetchAssets(withLocalIdentifiers: [localIdentifier], options: nil)
        guard let asset = assets.firstObject else { return nil }
        return await withCheckedContinuation { continuation in
            let opts = PHImageRequestOptions()
            opts.deliveryMode = .highQualityFormat
            opts.isNetworkAccessAllowed = false
            opts.resizeMode = .fast
            manager.requestImage(
                for: asset,
                targetSize: CGSize(width: 320, height: 320),
                contentMode: .aspectFill,
                options: opts
            ) { image, _ in
                continuation.resume(returning: image)
            }
        }
    }
}
