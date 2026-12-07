import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import Photos
import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

@MainActor
final class LivmoStore: ObservableObject {

    @AppStorage("compatMode") var compatMode: Bool = true
    @AppStorage("autoSaveToGallery") var autoSaveToGallery: Bool = true
    @AppStorage("targetFormat") var targetFormatRaw: String = TargetFormat.auto.rawValue
    @AppStorage("themeMode") var themeModeRaw: String = ThemeMode.system.rawValue
    @AppStorage("appLanguage") var appLanguageRaw: String = AppLanguage.system.rawValue

    var targetFormat: TargetFormat {
        get { TargetFormat(rawValue: targetFormatRaw) ?? .auto }
        set {
            targetFormatRaw = newValue.rawValue
            objectWillChange.send()
        }
    }

    @Published var activeTab: AppTab = .gallery
    @Published var galleryFilter: GalleryFilter = .all
    @Published var isGallerySelectionMode: Bool = false
    @Published var hasGalleryPermission: Bool = false
    @Published var isLimitedGalleryAccess: Bool = false
    @Published var isGalleryPermissionDenied: Bool = false
    @Published var isScanningGallery: Bool = false
    @Published var isRefreshingGallery: Bool = false
    @Published var scanProgressText: String? = nil
    @Published var galleryItems: [MediaTaskItem] = []
    @Published var importItems: [MediaTaskItem] = []
    @Published var recentGalleryOutputs: [URL] = []
    @Published var selectedItemID: String? = nil
    @Published var isImporting: Bool = false
    @Published var isProcessing: Bool = false
    var activeImportCount: Int = 0
    @Published var convertDone: Int = 0
    @Published var convertTotal: Int = 0
    @Published var convertStageText: String? = nil
    @Published var statusBanner: String? = nil
    @Published var statusBannerIsError: Bool = false
    @Published var lastFailedItemIDs: [String] = []
    @Published var lastConvertedOriginalAssetIDs: [String] = []
    @Published var settingsMessage: String? = nil
    @Published var cacheSizeBytes: Int64 = 0

    let transcoder = AppleMediaTranscoder()
    var lastFailedIsGallery: Bool = true
    private var scanTask: Task<Void, Never>? = nil
    private var scanToken = UUID()
    var conversionTask: Task<Void, Never>? = nil
    var conversionToken = UUID()
    var activeWorkDirNames: Set<String> = []
    private var photoObserver: PhotoLibraryObserver? = nil

    lazy var workRoot: URL = {
        let base = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        let dir = base.appendingPathComponent("livmo_work", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }()

    var themeMode: ThemeMode {
        get { ThemeMode(rawValue: themeModeRaw) ?? .system }
        set {
            themeModeRaw = newValue.rawValue
            objectWillChange.send()
        }
    }

    var appLanguage: AppLanguage {
        get { AppLanguage(rawValue: appLanguageRaw) ?? .system }
        set {
            appLanguageRaw = newValue.rawValue
            objectWillChange.send()
        }
    }

    var appLocale: Locale {
        switch appLanguage {
        case .system: return .autoupdatingCurrent
        case .zh: return Locale(identifier: "zh-Hans")
        case .en: return Locale(identifier: "en")
        }
    }

    var preferredColorScheme: ColorScheme? {
        switch themeMode {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }

    var currentList: [MediaTaskItem] {
        switch activeTab {
        case .import:
            return importItems
        case .gallery:
            switch galleryFilter {
            case .all: return galleryItems
            case .liveOnly: return galleryItems.filter(\.isLivePhoto)
            case .googleMotion: return galleryItems.filter(\.isGoogleMotion)
            case .huaweiLive: return galleryItems.filter(\.isHuaweiLive)
            case .vivoLive: return galleryItems.filter(\.isVivoLive)
            }
        }
    }

    var selectedItem: MediaTaskItem? {
        guard let selectedItemID else { return nil }
        return currentList.first(where: { $0.id == selectedItemID })
    }

    static func resolveTargetFormat(_ selectedTarget: TargetFormat, for item: MediaTaskItem) -> TargetFormat {
        if selectedTarget != .auto {
            return selectedTarget
        }
        return item.isLivePhoto ? .motionPhoto : .livePhoto
    }

    func resolvedConvertLabel(for items: [MediaTaskItem]) -> String {
        if targetFormat != .auto {
            return targetFormat.shortLabel
        }
        guard !items.isEmpty else { return L10n.targetFormatAuto }
        let resolved = Set(items.map { Self.resolveTargetFormat(targetFormat, for: $0) })
        if resolved.count == 1, let single = resolved.first {
            return single.shortLabel
        }
        return L10n.targetFormatAuto
    }

    func dismissStatusBanner() {
        statusBanner = nil
        statusBannerIsError = false
        lastFailedItemIDs = []
        lastConvertedOriginalAssetIDs = []
    }

    func setBanner(_ text: String, isError: Bool = false) {
        statusBanner = text
        statusBannerIsError = isError
    }

    init() {
        updateGalleryAuthorizationState()
        cleanupStaleWorkDirs()
        if hasGalleryPermission {
            activeTab = .gallery
            ensurePhotoObserverRegistered()
            scanGallery()
        }
        drainPendingSharedInbox()
    }

    private func ensurePhotoObserverRegistered() {
        guard photoObserver == nil else { return }
        let observer = PhotoLibraryObserver { [weak self] in
            guard let self else { return }
            self.updateGalleryAuthorizationState()
            if self.hasGalleryPermission && self.scanTask == nil && !self.isProcessing {
                self.scanGallery()
            }
        }
        photoObserver = observer
        PHPhotoLibrary.shared().register(observer)
    }

    deinit {
        if let observer = photoObserver {
            PHPhotoLibrary.shared().unregisterChangeObserver(observer)
        }
    }

    private func updateGalleryAuthorizationState() {
        let status = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        hasGalleryPermission = (status == .authorized || status == .limited)
        isLimitedGalleryAccess = (status == .limited)
        isGalleryPermissionDenied = (status == .denied || status == .restricted)
    }

    func refreshGalleryPermissionOnForeground() {
        let wasGranted = hasGalleryPermission
        updateGalleryAuthorizationState()
        if hasGalleryPermission && (!wasGranted || galleryItems.isEmpty) {
            ensurePhotoObserverRegistered()
            scanGallery()
        }
        drainPendingSharedInbox()
    }

    func requestGalleryAccessAndScan() {
        let current = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        if current == .denied || current == .restricted {
            openSystemSettings()
            return
        }
        Task {
            let status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
            let granted = (status == .authorized || status == .limited)
            hasGalleryPermission = granted
            isLimitedGalleryAccess = (status == .limited)
            isGalleryPermissionDenied = (status == .denied || status == .restricted)
            if granted {
                ensurePhotoObserverRegistered()
                scanGallery()
            }
        }
    }

    func openSystemSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }

    func presentLimitedLibraryPicker() {
        guard let scene = UIApplication.shared.connectedScenes
            .compactMap({ $0 as? UIWindowScene })
            .first(where: { $0.activationState == .foregroundActive }),
              let rootVC = scene.windows.first(where: { $0.isKeyWindow })?.rootViewController
        else { return }
        var topVC = rootVC
        while let presented = topVC.presentedViewController {
            topVC = presented
        }
        PHPhotoLibrary.shared().presentLimitedLibraryPicker(from: topVC)
    }

    func refreshGallery() async {
        scanGallery(isUserRefresh: true)
        if let task = scanTask {
            await task.value
        }
    }

    func scanGallery(isUserRefresh: Bool = false) {
        updateGalleryAuthorizationState()
        guard hasGalleryPermission else { return }
        if scanTask != nil {
            if isUserRefresh { isRefreshingGallery = true }
            return
        }

        isScanningGallery = true
        if isUserRefresh {
            isRefreshingGallery = true
        }
        scanProgressText = L10n.galleryScanning

        let myScanToken = UUID()
        scanToken = myScanToken
        scanTask = Task { [weak self] in
            guard let self else { return }
            defer {
                if self.scanToken == myScanToken {
                    self.isScanningGallery = false
                    self.isRefreshingGallery = false
                    self.scanProgressText = nil
                    self.scanTask = nil
                }
            }
            do {
                let results = try await PhotosGalleryService.scanIncremental(
                    onProgress: { [weak self] done, total, found in
                        Task { @MainActor in
                            guard let self, self.scanToken == myScanToken else { return }
                            self.scanProgressText = L10n.s(
                                "正在扫描 \(done) / \(total) · 已发现 \(found) 张",
                                "Scanning \(done) / \(total) · \(found) found"
                            )
                        }
                    },
                    onPartialResults: { [weak self] partial in
                        Task { @MainActor in
                            guard let self, self.scanToken == myScanToken else { return }
                            self.applyGalleryScanResults(partial)
                        }
                    }
                )
                guard self.scanToken == myScanToken else { return }
                self.applyGalleryScanResults(results)
            } catch is CancellationError {
                // Deliberately cancelled by user rebuild
            } catch {
                guard self.scanToken == myScanToken else { return }
                self.setBanner(error.localizedDescription, isError: true)
            }
        }
    }

    func forceFullGalleryRescan() {
        scanToken = UUID()
        scanTask?.cancel()
        scanTask = nil
        isScanningGallery = false
        GalleryIndexStore.shared.clear()
        galleryItems = []
        activeTab = .gallery
        settingsMessage = L10n.s("已重建索引，正在后台全量扫描…", "Index cleared; full rescan started…")
        scanGallery()
    }

    func setGallerySelectionMode(_ enabled: Bool) {
        isGallerySelectionMode = enabled
        if !enabled {
            selectedItemID = nil
            for idx in galleryItems.indices where galleryItems[idx].selected {
                galleryItems[idx].selected = false
            }
        }
    }

    func toggleGallerySelection(_ id: String) {
        guard let idx = galleryItems.firstIndex(where: { $0.id == id }) else { return }
        galleryItems[idx].selected.toggle()
        selectedItemID = id
    }

    func applyGalleryRangeSelection(
        visibleIds: [String],
        anchorId: String,
        currentId: String,
        targetSelected: Bool,
        baseline: [String: Bool]
    ) {
        guard let aIdx = visibleIds.firstIndex(of: anchorId),
              let cIdx = visibleIds.firstIndex(of: currentId)
        else { return }
        let lo = min(aIdx, cIdx)
        let hi = max(aIdx, cIdx)
        let rangeIds = Set(visibleIds[lo...hi])
        for idx in galleryItems.indices {
            let id = galleryItems[idx].id
            if rangeIds.contains(id) {
                if galleryItems[idx].isConvertible && galleryItems[idx].selected != targetSelected {
                    galleryItems[idx].selected = targetSelected
                }
            } else if let base = baseline[id], galleryItems[idx].selected != base {
                galleryItems[idx].selected = base
            }
        }
    }

    func toggleSelectAllCurrentGallery() {
        let visible = currentList.filter(\.isConvertible)
        guard !visible.isEmpty else { return }
        let fmt = targetFormat
        let preferred = visible.filter { !$0.alreadyMatchesTarget(fmt) }
        let pool = preferred.isEmpty ? visible : preferred
        let poolIDs = Set(pool.map(\.id))

        let allSelected = galleryItems
            .filter { poolIDs.contains($0.id) }
            .allSatisfy(\.selected)

        if allSelected {
            let visibleIDs = Set(visible.map(\.id))
            for idx in galleryItems.indices where visibleIDs.contains(galleryItems[idx].id) {
                galleryItems[idx].selected = false
            }
        } else {
            for idx in galleryItems.indices where poolIDs.contains(galleryItems[idx].id) {
                galleryItems[idx].selected = true
            }
        }
    }

    func updateItem(id: String, isGallery: Bool, mutate: (inout MediaTaskItem) -> Void) {
        if isGallery {
            if let idx = galleryItems.firstIndex(where: { $0.id == id }) {
                mutate(&galleryItems[idx])
            }
        } else {
            if let idx = importItems.firstIndex(where: { $0.id == id }) {
                mutate(&importItems[idx])
            }
        }
    }

    private func applyGalleryScanResults(_ scanned: [ScannedGalleryAsset]) {
        let existingById = Dictionary(uniqueKeysWithValues: galleryItems.map { ($0.id, $0) })
        let updated = scanned.map { asset in
            let prev = existingById[asset.id]
            return MediaTaskItem(
                id: asset.id,
                assetIdentifier: asset.id,
                inputURL: nil,
                displayName: asset.displayName,
                kind: asset.isMotionPhoto ? .motionPhoto : (asset.isLivePhoto ? .livePhotoImage : .stillImage),
                imageFormat: asset.imageFormat,
                motionVersion: asset.motionVersion,
                fileSize: asset.fileSize,
                assetId: asset.assetId,
                videoOffset: asset.videoOffset,
                videoLength: asset.videoLength,
                presentationTimestampUs: asset.presentationTimestampUs,
                pairedVideoURL: nil,
                pairedVideoIdentifier: asset.pairedVideoIdentifier,
                pairedVideoName: asset.pairedVideoName,
                status: prev?.status ?? .ready,
                outputURLs: prev?.outputURLs ?? [],
                message: prev?.message,
                selected: prev?.selected ?? false
            )
        }
        if updated != galleryItems {
            galleryItems = updated
        }
    }

    private func cleanupStaleWorkDirs() {
        let root = workRoot
        Task.detached(priority: .utility) {
            let fm = FileManager.default
            let cutoff = Date().addingTimeInterval(-24 * 60 * 60)
            guard let children = try? fm.contentsOfDirectory(
                at: root,
                includingPropertiesForKeys: [.contentModificationDateKey]
            ) else { return }

            for child in children {
                let name = child.lastPathComponent
                guard name.hasPrefix("import_") || name.hasPrefix("out_") || name.hasPrefix("convert_tmp_") else {
                    continue
                }
                let mod = (try? child.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? Date()
                if mod < cutoff {
                    try? fm.removeItem(at: child)
                }
            }

            // Clean up any stale Share Extension SharedInbox batches older than 24h
            if let container = fm.containerURL(forSecurityApplicationGroupIdentifier: "group.com.livmo.app") {
                let inbox = container.appendingPathComponent("SharedInbox", isDirectory: true)
                if let batches = try? fm.contentsOfDirectory(
                    at: inbox,
                    includingPropertiesForKeys: [.contentModificationDateKey]
                ) {
                    for batch in batches {
                        let mod = (try? batch.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? Date()
                        if mod < cutoff {
                            try? fm.removeItem(at: batch)
                        }
                    }
                }
            }
        }
    }

    nonisolated static func directorySize(at url: URL) -> Int64 {
        let fm = FileManager.default
        guard let enumerator = fm.enumerator(
            at: url,
            includingPropertiesForKeys: [.isRegularFileKey, .fileSizeKey]
        ) else { return 0 }
        var total: Int64 = 0
        for case let fileURL as URL in enumerator {
            guard let vals = try? fileURL.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey]),
                  vals.isRegularFile == true
            else { continue }
            total += Int64(vals.fileSize ?? 0)
        }
        return total
    }
}

private final class PhotoLibraryObserver: NSObject, PHPhotoLibraryChangeObserver, @unchecked Sendable {
    private let onChange: @MainActor () -> Void

    init(onChange: @escaping @MainActor () -> Void) {
        self.onChange = onChange
    }

    func photoLibraryDidChange(_ changeInstance: PHChange) {
        Task { @MainActor in
            onChange()
        }
    }
}
