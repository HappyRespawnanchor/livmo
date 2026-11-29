import Photos
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

struct ImportTabView: View {
    @EnvironmentObject private var store: LivmoStore
    let isRegularWidth: Bool
    let onOpenSettings: () -> Void
    let onInspectMobile: () -> Void

    @State private var showLegacyPicker = false
    @State private var showFileImporter = false

    private var convertibleCount: Int {
        store.importItems.filter { $0.isConvertible && $0.status != .done }.count
    }

    var body: some View {
        HStack(spacing: 16) {
            VStack(spacing: 12) {
                ActiveSettingsStrip(onTap: onOpenSettings)

                LivmoGlassContainer(spacing: 10) {
                    HStack(spacing: 10) {
                        if #available(iOS 16.0, *) {
                            ModernPhotosPickerButton()
                        } else {
                            Button {
                                showLegacyPicker = true
                            } label: {
                                Label(L10n.pickPhotos, systemImage: "photo.on.rectangle")
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 6)
                            }
                            .livmoGlassButtonStyle(prominent: false)
                            .tint(Color.livmoAccent)
                        }

                        Button {
                            showFileImporter = true
                        } label: {
                            Label(L10n.pickFiles, systemImage: "folder")
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 6)
                        }
                        .livmoGlassButtonStyle(prominent: false)
                        .tint(Color.livmoAccent)
                    }
                }

                if store.importItems.isEmpty {
                    emptyPlaceholder
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    List(store.importItems) { item in
                        ImportQueueRow(
                            item: item,
                            isSelected: item.id == store.selectedItemID,
                            onSelect: {
                                store.selectedItemID = item.id
                                if !isRegularWidth { onInspectMobile() }
                            },
                            onRemove: {
                                store.removeImportItem(item.id)
                            }
                        )
                        .listRowInsets(EdgeInsets(top: 6, leading: 0, bottom: 6, trailing: 0))
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                    }
                    .listStyle(.plain)
                }

                if convertibleCount > 0 || store.isProcessing {
                    Button {
                        store.convertImportQueue()
                    } label: {
                        HStack(spacing: 8) {
                            if store.isProcessing {
                                ProgressView()
                                    .tint(.white)
                            } else {
                                Image(systemName: "play.fill")
                            }
                            Text("\(L10n.convertNow) (\(convertibleCount))")
                                .font(.body.weight(.semibold))
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                    }
                    .livmoGlassButtonStyle(prominent: true)
                    .disabled(convertibleCount == 0 || store.isProcessing)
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
        .sheet(isPresented: $showLegacyPicker) {
            LegacyPhotosPickerSheet { urls in
                store.importFileURLs(urls)
            }
        }
        .fileImporter(
            isPresented: $showFileImporter,
            allowedContentTypes: [.image, .movie, .quickTimeMovie, .mpeg4Movie, .item],
            allowsMultipleSelection: true
        ) { result in
            if case .success(let urls) = result {
                store.importFileURLs(urls)
            }
        }
    }

    private var emptyPlaceholder: some View {
        GeometryReader { proxy in
            let isCompactHeight = proxy.size.height < 220
            ScrollView {
                Group {
                    if isCompactHeight {
                        HStack(spacing: 14) {
                            starIcon(size: 44, iconSize: 20)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(L10n.emptyTitle)
                                    .font(.headline)
                                Text(L10n.emptyDesc)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer(minLength: 0)
                        }
                        .padding(16)
                    } else {
                        VStack(spacing: 12) {
                            starIcon(size: 60, iconSize: 28)
                            Text(L10n.emptyTitle)
                                .font(.headline)
                            Text(L10n.emptyDesc)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .multilineTextAlignment(.center)
                        }
                        .padding(24)
                    }
                }
                .frame(maxWidth: .infinity, minHeight: proxy.size.height)
            }
            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 20))
        }
    }

    private func starIcon(size: CGFloat, iconSize: CGFloat) -> some View {
        ZStack {
            Circle()
                .fill(Color.livmoAccent.opacity(0.16))
                .frame(width: size, height: size)
            Image(systemName: "sparkles")
                .font(.system(size: iconSize, weight: .semibold))
                .foregroundStyle(Color.livmoAccent)
        }
    }
}

private struct ImportQueueRow: View {
    let item: MediaTaskItem
    let isSelected: Bool
    let onSelect: () -> Void
    let onRemove: () -> Void

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: 12) {
                statusIcon
                VStack(alignment: .leading, spacing: 3) {
                    Text(item.displayName)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                    Text(item.message ?? defaultSummary)
                        .font(.caption)
                        .foregroundStyle(item.status == .failed ? .red : .secondary)
                        .lineLimit(2)
                }
                Spacer()
                Button(role: .destructive, action: onRemove) {
                    Image(systemName: "trash")
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .background(
                isSelected ? Color.livmoAccent.opacity(0.14) : Color(.secondarySystemGroupedBackground),
                in: RoundedRectangle(cornerRadius: 16)
            )
        }
        .buttonStyle(.plain)
    }

    private var statusIcon: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 10)
                .fill(Color.livmoAccent.opacity(0.14))
                .frame(width: 40, height: 40)
            switch item.status {
            case .converting:
                ProgressView()
            case .done:
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(Color.livmoAccent)
            case .failed:
                Image(systemName: "exclamationmark.triangle.fill")
                    .foregroundStyle(.red)
            default:
                Image(systemName: item.isMotionPhoto ? "film" : "photo")
                    .foregroundStyle(Color.livmoAccent)
            }
        }
    }

    private var defaultSummary: String {
        if item.isMotionPhoto {
            return L10n.s("动态照片 · 可转为实况照片", "Motion Photo · Ready to convert")
        }
        if item.isLivePhoto {
            let name = item.pairedVideoURL?.lastPathComponent ?? ".mov"
            return L10n.s("实况照片（已配对 \(name)）", "Live Photo (paired \(name))")
        }
        return L10n.kindStill
    }
}

@available(iOS 16.0, *)
private struct ModernPhotosPickerButton: View {
    @EnvironmentObject private var store: LivmoStore
    @State private var pickedItems: [PhotosPickerItem] = []

    var body: some View {
        PhotosPicker(
            selection: $pickedItems,
            maxSelectionCount: 50,
            matching: .images,
            preferredItemEncoding: .current,
            photoLibrary: .shared()
        ) {
            Label(L10n.pickPhotos, systemImage: "photo.on.rectangle")
                .frame(maxWidth: .infinity)
                .padding(.vertical, 6)
        }
        .livmoGlassButtonStyle(prominent: false)
        .tint(Color.livmoAccent)
        .onChange(of: pickedItems) { newItems in
            guard !newItems.isEmpty else { return }
            store.importPickedPhotoItems(newItems)
            pickedItems = []
        }
    }
}

private struct LegacyPhotosPickerSheet: UIViewControllerRepresentable {
    let onPicked: ([URL]) -> Void
    @Environment(\.dismiss) private var dismiss

    func makeCoordinator() -> Coordinator {
        Coordinator(onPicked: onPicked, dismiss: dismiss)
    }

    func makeUIViewController(context: Context) -> PHPickerViewController {
        var config = PHPickerConfiguration(photoLibrary: .shared())
        config.selectionLimit = 50
        config.filter = .images
        let picker = PHPickerViewController(configuration: config)
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ uiViewController: PHPickerViewController, context: Context) {}

    final class Coordinator: NSObject, PHPickerViewControllerDelegate {
        let onPicked: ([URL]) -> Void
        let dismiss: DismissAction

        init(onPicked: @escaping ([URL]) -> Void, dismiss: DismissAction) {
            self.onPicked = onPicked
            self.dismiss = dismiss
        }

        func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
            dismiss()
            guard !results.isEmpty else { return }

            let tmpDir = FileManager.default.temporaryDirectory
                .appendingPathComponent("livmo_legacy_pick_\(UUID().uuidString)", isDirectory: true)
            try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)

            let group = DispatchGroup()
            let collector = PickedURLCollector()

            for result in results {
                let provider = result.itemProvider
                if provider.canLoadObject(ofClass: PHLivePhoto.self) {
                    group.enter()
                    provider.loadObject(ofClass: PHLivePhoto.self) { obj, _ in
                        guard let livePhoto = obj as? PHLivePhoto else {
                            group.leave()
                            return
                        }
                        Task {
                            if let (imgURL, vidURL) = try? await PhotosGalleryService.exportLivePhotoFiles(livePhoto, workingDir: tmpDir) {
                                collector.append(imgURL)
                                if let vidURL { collector.append(vidURL) }
                            }
                            group.leave()
                        }
                    }
                    continue
                }

                guard provider.hasItemConformingToTypeIdentifier(UTType.image.identifier) else { continue }
                group.enter()
                provider.loadFileRepresentation(forTypeIdentifier: UTType.image.identifier) { srcURL, _ in
                    defer { group.leave() }
                    guard let srcURL else { return }
                    let dest = tmpDir.appendingPathComponent(srcURL.lastPathComponent)
                    if (try? FileManager.default.copyItem(at: srcURL, to: dest)) != nil {
                        collector.append(dest)
                    }
                }
            }

            group.notify(queue: .main) {
                let collected = collector.snapshot()
                if !collected.isEmpty {
                    self.onPicked(collected)
                }
            }
        }
    }
}

private final class PickedURLCollector: @unchecked Sendable {
    private let lock = NSLock()
    private var urls: [URL] = []

    func append(_ url: URL) {
        lock.lock()
        urls.append(url)
        lock.unlock()
    }

    func snapshot() -> [URL] {
        lock.lock()
        defer { lock.unlock() }
        return urls
    }
}
