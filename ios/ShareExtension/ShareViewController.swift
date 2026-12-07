import Photos
import UIKit
import UniformTypeIdentifiers

final class ShareViewController: UIViewController {
    private let appGroupID = "group.com.livmo.app"
    private var didStart = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = UIColor.systemBackground.withAlphaComponent(0.92)

        let stack = UIStackView()
        stack.axis = .vertical
        stack.alignment = .center
        stack.spacing = 12
        stack.translatesAutoresizingMaskIntoConstraints = false

        let spinner = UIActivityIndicatorView(style: .large)
        spinner.startAnimating()

        let label = UILabel()
        label.text = "Livmo"
        label.font = UIFont.preferredFont(forTextStyle: .headline)

        stack.addArrangedSubview(spinner)
        stack.addArrangedSubview(label)
        view.addSubview(stack)

        NSLayoutConstraint.activate([
            stack.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            stack.centerYAnchor.constraint(equalTo: view.centerYAnchor),
        ])
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard !didStart else { return }
        didStart = true
        Task { await handleSharedItems() }
    }

    private func handleSharedItems() async {
        guard let containerURL = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroupID) else {
            await showSharedContainerErrorAndFinish()
            return
        }

        let batchID = UUID().uuidString
        let batchDir = containerURL
            .appendingPathComponent("SharedInbox", isDirectory: true)
            .appendingPathComponent(batchID, isDirectory: true)
        try? FileManager.default.createDirectory(at: batchDir, withIntermediateDirectories: true)

        let items = (extensionContext?.inputItems as? [NSExtensionItem]) ?? []
        var savedCount = 0

        for item in items {
            let providers = item.attachments ?? []
            for provider in providers {
                if provider.canLoadObject(ofClass: PHLivePhoto.self),
                   await copyLivePhotoAttachment(provider: provider, to: batchDir) {
                    savedCount += 2
                    continue
                }

                let hasImage = provider.hasItemConformingToTypeIdentifier(UTType.image.identifier)
                let hasMovie = provider.hasItemConformingToTypeIdentifier(UTType.movie.identifier)

                if hasImage && hasMovie {
                    if await copyAttachment(provider: provider, typeIdentifier: UTType.image.identifier, to: batchDir) {
                        savedCount += 1
                    }
                    if await copyAttachment(provider: provider, typeIdentifier: UTType.movie.identifier, to: batchDir) {
                        savedCount += 1
                    }
                } else if hasMovie {
                    if await copyAttachment(provider: provider, typeIdentifier: UTType.movie.identifier, to: batchDir) {
                        savedCount += 1
                    }
                } else if hasImage {
                    if await copyAttachment(provider: provider, typeIdentifier: UTType.image.identifier, to: batchDir) {
                        savedCount += 1
                    }
                } else if provider.hasItemConformingToTypeIdentifier(UTType.data.identifier) {
                    if await copyAttachment(provider: provider, typeIdentifier: UTType.data.identifier, to: batchDir) {
                        savedCount += 1
                    }
                }
            }
        }

        if savedCount > 0, let url = URL(string: "livmo://import?batch=\(batchID)") {
            await openHostApp(url: url)
        } else {
            try? FileManager.default.removeItem(at: batchDir)
        }
        finishExtension()
    }

    private func copyLivePhotoAttachment(provider: NSItemProvider, to dir: URL) async -> Bool {
        let livePhoto: PHLivePhoto? = await withCheckedContinuation { continuation in
            provider.loadObject(ofClass: PHLivePhoto.self) { object, _ in
                continuation.resume(returning: object as? PHLivePhoto)
            }
        }
        guard let livePhoto else { return false }
        let resources = PHAssetResource.assetResources(for: livePhoto)
        guard let photoRes = resources.first(where: { $0.type == .fullSizePhoto })
            ?? resources.first(where: { $0.type == .photo })
            ?? resources.first(where: { $0.type == .alternatePhoto }),
              let videoRes = resources.first(where: { $0.type == .fullSizePairedVideo })
            ?? resources.first(where: { $0.type == .pairedVideo })
        else { return false }

        let photoDest = uniqueDestination(in: dir, filename: photoRes.originalFilename)
        let stem = photoDest.deletingPathExtension().lastPathComponent
        let videoExt = URL(fileURLWithPath: videoRes.originalFilename).pathExtension
        let videoDest = dir.appendingPathComponent("\(stem).\(videoExt.isEmpty ? "mov" : videoExt)")
        do {
            try await writeAssetResource(photoRes, to: photoDest)
            try await writeAssetResource(videoRes, to: videoDest)
            return true
        } catch {
            try? FileManager.default.removeItem(at: photoDest)
            try? FileManager.default.removeItem(at: videoDest)
            return false
        }
    }

    private func writeAssetResource(_ resource: PHAssetResource, to url: URL) async throws {
        let options = PHAssetResourceRequestOptions()
        options.isNetworkAccessAllowed = true
        try? FileManager.default.removeItem(at: url)
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            PHAssetResourceManager.default().writeData(for: resource, toFile: url, options: options) { error in
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: ())
                }
            }
        }
    }

    private func uniqueDestination(in dir: URL, filename: String) -> URL {
        let rawName = URL(fileURLWithPath: filename).lastPathComponent
        let safeName = (rawName.isEmpty || rawName == "." || rawName == "..") ? UUID().uuidString : rawName
        var dest = dir.appendingPathComponent(safeName)
        if FileManager.default.fileExists(atPath: dest.path) {
            let stem = dest.deletingPathExtension().lastPathComponent
            let ext = dest.pathExtension
            let suffix = String(UUID().uuidString.prefix(5))
            dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem)_\(suffix)" : "\(stem)_\(suffix).\(ext)")
        }
        return dest
    }

    private func copyAttachment(provider: NSItemProvider, typeIdentifier: String, to dir: URL) async -> Bool {
        await withCheckedContinuation { continuation in
            provider.loadFileRepresentation(forTypeIdentifier: typeIdentifier) { srcURL, _ in
                guard let srcURL else {
                    continuation.resume(returning: false)
                    return
                }
                let dest = self.uniqueDestination(in: dir, filename: srcURL.lastPathComponent)
                do {
                    try FileManager.default.copyItem(at: srcURL, to: dest)
                    continuation.resume(returning: true)
                } catch {
                    continuation.resume(returning: false)
                }
            }
        }
    }

    @MainActor
    private func openHostApp(url: URL) async {
        let opened = await withCheckedContinuation { (continuation: CheckedContinuation<Bool, Never>) in
            guard let context = extensionContext else {
                continuation.resume(returning: false)
                return
            }
            context.open(url) { success in
                continuation.resume(returning: success)
            }
        }
        if !opened {
            // Avoid referencing UIApplication.open(_:options:completionHandler:) directly
            // because it is marked unavailable under APPLICATION_EXTENSION_API_ONLY = YES.
            let selector = NSSelectorFromString("openURL:")
            var responder: UIResponder? = self
            while let current = responder {
                if current.responds(to: selector) {
                    _ = current.perform(selector, with: url)
                    break
                }
                responder = current.next
            }
        }
    }

    @MainActor
    private func showSharedContainerErrorAndFinish() {
        let isZh = Locale.preferredLanguages.first?.hasPrefix("zh") == true
        let alert = UIAlertController(
            title: isZh ? "无法读取共享容器" : "Shared Container Unavailable",
            message: isZh
                ? "由于当前签名的 App Group 权限受限，无法从系统分享面板直接导入文件。请改用“用 Livmo 打开”，或在 App 内通过“选照片 / 选文件”导入。"
                : "App Group container access is unavailable under the current signing profile. Please open Livmo directly and use Photos / Files import instead.",
            preferredStyle: .alert
        )
        alert.addAction(UIAlertAction(title: isZh ? "知道了" : "OK", style: .default) { [weak self] _ in
            self?.finishExtension()
        })
        present(alert, animated: true)
    }

    @MainActor
    private func finishExtension() {
        extensionContext?.completeRequest(returningItems: nil)
    }
}
