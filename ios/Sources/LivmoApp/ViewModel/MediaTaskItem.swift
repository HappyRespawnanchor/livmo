import Foundation
#if canImport(LivmoFFI)
import LivmoFFI
#endif

enum AppTab: String, CaseIterable, Identifiable {
    case gallery
    case `import`
    var id: String { rawValue }
}

enum GalleryFilter: String, CaseIterable, Identifiable {
    case all
    case liveOnly
    case googleMotion
    case huaweiLive
    case vivoLive
    var id: String { rawValue }
}

enum ThemeMode: String, CaseIterable, Identifiable {
    case system
    case light
    case dark
    var id: String { rawValue }
}

enum ConversionStatus: Equatable {
    case ready
    case converting
    case done
    case failed
    case skipped
}

enum TargetFormat: String, CaseIterable, Identifiable {
    case auto
    case livePhoto
    case motionPhoto
    case huaweiLive
    case vivoLive
    var id: String { rawValue }

    var shortLabel: String {
        switch self {
        case .auto: return L10n.targetFormatAuto
        case .livePhoto: return L10n.targetFormatLive
        case .motionPhoto: return L10n.targetFormatMotion
        case .huaweiLive: return L10n.targetFormatHuawei
        case .vivoLive: return L10n.targetFormatVivo
        }
    }
}

struct MediaTaskItem: Identifiable, Equatable {
    let id: String
    let assetIdentifier: String?
    let inputURL: URL?
    let displayName: String
    let kind: FfiMediaKind
    let imageFormat: String?
    var motionVersion: String? = nil
    let fileSize: UInt64
    let assetId: String?
    var videoOffset: UInt64? = nil
    let videoLength: UInt64?
    let presentationTimestampUs: Int64?
    var pairedVideoURL: URL?
    var pairedVideoIdentifier: String? = nil
    var pairedVideoName: String? = nil
    var vivoPairId: String? = nil
    var status: ConversionStatus = .ready
    var outputURLs: [URL] = []
    var message: String? = nil
    var selected: Bool = false

    var isMotionPhoto: Bool {
        kind == .motionPhoto
    }

    var isHuaweiLive: Bool {
        kind == .motionPhoto && motionVersion == "huawei_live"
    }

    var isNewVivoLive: Bool {
        kind == .motionPhoto && motionVersion == "vivo_live"
    }

    var isVivoLivePair: Bool {
        !isMotionPhoto &&
            (pairedVideoURL != nil || pairedVideoIdentifier != nil) &&
            (motionVersion == "vivo_live" || pairedVideoURL?.pathExtension.lowercased() == "mp4")
    }

    var isVivoLive: Bool {
        isNewVivoLive || isVivoLivePair
    }

    var isGoogleMotion: Bool {
        kind == .motionPhoto && !isHuaweiLive && !isVivoLive
    }

    var isLivePhoto: Bool {
        (kind == .livePhotoImage || kind == .stillImage) && !isVivoLivePair &&
            (pairedVideoURL != nil || pairedVideoIdentifier != nil || assetIdentifier != nil)
    }

    var isConvertible: Bool {
        isMotionPhoto || isLivePhoto || isVivoLivePair
    }

    func alreadyMatchesTarget(_ target: TargetFormat) -> Bool {
        switch target {
        case .auto:
            return false
        case .livePhoto:
            return isLivePhoto && !isMotionPhoto
        case .motionPhoto:
            return isGoogleMotion && imageFormat == "jpeg"
        case .huaweiLive:
            return isHuaweiLive
        case .vivoLive:
            return isNewVivoLive
        }
    }

    static func == (lhs: MediaTaskItem, rhs: MediaTaskItem) -> Bool {
        lhs.id == rhs.id &&
            lhs.status == rhs.status &&
            lhs.selected == rhs.selected &&
            lhs.motionVersion == rhs.motionVersion &&
            lhs.videoOffset == rhs.videoOffset &&
            lhs.outputURLs == rhs.outputURLs &&
            lhs.message == rhs.message &&
            lhs.pairedVideoURL == rhs.pairedVideoURL &&
            lhs.pairedVideoIdentifier == rhs.pairedVideoIdentifier
    }
}
