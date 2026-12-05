import Foundation

enum AppLanguage: String, CaseIterable, Identifiable {
    case system
    case zh
    case en
    var id: String { rawValue }
}

enum L10n {
    static var isZh: Bool {
        switch UserDefaults.standard.string(forKey: "appLanguage") {
        case AppLanguage.zh.rawValue:
            return true
        case AppLanguage.en.rawValue:
            return false
        default:
            return Locale.preferredLanguages.first?.hasPrefix("zh") == true
        }
    }

    static func s(_ zh: String, _ en: String) -> String {
        isZh ? zh : en
    }

    static let appName = "Livmo"
    static var tagline: String { s("动态照片三向无损互转", "Dynamic Photo 3-Way Converter") }

    static var tabImport: String { s("导入", "Import") }
    static var tabGallery: String { s("相册", "Gallery") }

    static var pickPhotos: String { s("选照片", "Photos") }
    static var pickFiles: String { s("选文件", "Files") }
    static var convertNow: String { s("开始转换", "Convert") }
    static var clearDone: String { s("清理已完成", "Clear Done") }

    static var activeModeCompat: String { s("兼容模式", "Compat Mode") }
    static var activeModeLossless: String { s("无损原样", "Lossless") }
    static var activeSaveOn: String { s("自动存相册", "Save to Photos") }
    static var activeSaveOff: String { s("仅应用内输出", "App Storage Only") }

    static var emptyTitle: String { s("导入要转换的动态照片", "Import Dynamic Photos") }
    static var emptyDesc: String {
        s(
            "点上方“选照片”可从系统相册导入苹果实况照片或谷歌/华为动态照片；若导入散装的 .jpg/.heic + .mov 文件对，请使用“选文件”（支持分批或任意顺序）。",
            "Tap \"Photos\" for Dynamic Photos from your library, or \"Files\" for standalone (.jpg/.heic + .mov) pairs in any order."
        )
    }
    static var inspectorEmpty: String { s("选择一项以查看元数据与输出文件。", "Select an item to view details and output files.") }

    static var galleryPermTitle: String { s("自动发现相册中的动态照片", "Scan Photos for Dynamic Photos") }
    static var galleryPermDesc: String {
        s(
            "授权访问系统相册后，可自动筛选出苹果实况照片、谷歌动态照片与华为动态照片；若不想授权，也可以一直在“导入”页手动选取。",
            "Allow Photos access to automatically find Apple Live Photos, Google Motion Photos, and Huawei Dynamic Photos, or use the Import tab manually."
        )
    }
    static var galleryGrantScan: String { s("授权并扫描相册", "Allow & Scan Photos") }
    static var galleryDeniedDesc: String {
        s(
            "你之前已拒绝访问系统相册。请前往系统“设置 → Livmo → 照片”开启访问权限，开启后切回应用即可自动扫描。",
            "Photos access was previously denied. Please enable Photos access in Settings → Livmo → Photos, then return to the app."
        )
    }
    static var openSystemSettings: String { s("前往系统设置开启", "Open Settings") }
    static var partialAccessHint: String { s("仅授权访问部分照片", "Limited photo access") }
    static var addMorePhotos: String { s("添加照片", "Add Photos") }
    static var galleryGoImport: String { s("去手动导入", "Use Manual Import") }
    static var galleryScanning: String { s("正在扫描相册…", "Scanning library…") }
    static var galleryEmptyResult: String {
        s("相册里暂未发现动态照片，下拉可重新扫描。", "No Dynamic Photos found. Pull down to rescan.")
    }

    static var filterAll: String { s("全部", "All") }
    static var filterMotion: String { s("谷歌/华为动态", "Google / Huawei") }
    static var filterLive: String { s("苹果实况", "Apple Live") }
    static var selectAll: String { s("全选", "Select All") }
    static var deselectAll: String { s("取消全选", "Deselect All") }
    static var cancel: String { s("取消", "Cancel") }
    static var retry: String { s("重试", "Retry") }
    static var shareAllOutputs: String { s("分享全部", "Share All") }
    static var previewPlay: String { s("播放动态预览", "Play Dynamic Preview") }
    static var previewReplay: String { s("重播", "Replay") }
    static func gallerySelectionSummary(selected: Int, total: Int) -> String {
        if selected == 0 {
            return s("共 \(total) 张可转换 · 横滑可连续多选", "\(total) ready · Swipe to multi-select")
        }
        return s("已选 \(selected) / \(total) 张", "\(selected) / \(total) selected")
    }
    static var playbackTipIos: String {
        s(
            "提示：苹果“照片”无法直接播放谷歌或华为动态照片（显示为静态图属正常现象），转为苹果实况照片后即可播放；若将实况照片转为谷歌或华为动态照片，在 iOS 上也只会显示静态图，传给对应设备或专用工具即可动态播放。",
            "Note: Apple Photos cannot play Google Motion or Huawei Dynamic Photos directly (appearing still is normal)—convert them to Apple Live Photos to play. Conversely, Google/Huawei Dynamic Photos exported from iOS appear still until viewed on supported devices."
        )
    }

    static var kindMotion: String { s("谷歌动态照片", "Google Motion") }
    static var kindHuaweiLive: String { s("华为动态照片", "Huawei Dynamic") }
    static var kindVivoLive: String { s("vivo 动态照片", "vivo Live") }
    static var kindLive: String { s("苹果实况照片", "Apple Live") }
    static var kindStill: String { s("普通照片", "Still Photo") }
    static var kindVideo: String { s("视频", "Video") }

    static var settingsTitle: String { s("设置", "Settings") }
    static var sectionConversion: String { s("转换偏好", "Conversion") }
    static var targetFormatTitle: String { s("输出目标格式", "Target Format") }
    static var targetFormatAuto: String { s("智能默认", "Auto") }
    static var targetFormatLive: String { s("苹果实况照片", "Apple Live") }
    static var targetFormatMotion: String { s("谷歌动态照片", "Google Motion") }
    static var targetFormatHuawei: String { s("华为动态照片", "Huawei Dynamic") }
    static var targetFormatVivo: String { s("vivo 动态照片", "vivo Live") }
    static var compatMode: String { s("兼容模式", "Compatibility Mode") }
    static var compatSubtitle: String {
        s("自动转换苹果 HEIC/LPCM 与安卓播放兼容格式（视频流无损直拷）", "Adapt HEIC & LPCM audio via ImageIO/AVFoundation (video copied bit-exact)")
    }
    static var autoSaveGallery: String { s("保存到相册", "Save to Photos") }
    static var autoSaveSubtitle: String {
        s("转换完成后自动写入系统“照片”图库（实况图以原生 Live Photo 保存）", "Automatically save converted Motion & native Live Photos to Photos")
    }
    static var sectionAppearance: String { s("外观显示", "Appearance") }
    static var themeModeTitle: String { s("主题模式", "Theme") }
    static var themeSystem: String { s("跟随系统", "System") }
    static var themeLight: String { s("浅色", "Light") }
    static var themeDark: String { s("深色", "Dark") }
    static var languageTitle: String { s("应用语言", "Language") }
    static var languageSystem: String { s("跟随系统", "System") }
    static var languageZh: String { "简体中文" }
    static var languageEn: String { "English" }
    static var sectionStorage: String { s("相册与存储", "Gallery & Storage") }
    static var rebuildIndex: String { s("重建相册扫描索引", "Rebuild Gallery Index") }
    static var rebuildIndexDesc: String { s("清空本地索引缓存并全量重新扫描相册", "Clear cached index and perform a full rescan") }
    static var clearCache: String { s("清理临时缓存", "Clear Temporary Cache") }
    static var sectionAbout: String { s("关于与许可", "About & Licenses") }
    static func versionEngine(appVersion: String, coreVersion: String) -> String {
        s("iOS 壳 v\(appVersion) · Rust 核心库 v\(coreVersion)", "iOS App v\(appVersion) · Rust Core v\(coreVersion)")
    }
    static var licenseMit: String { s("基于 MIT 许可发布的自由与开源软件", "Released under the MIT License (Free & Open Source Software)") }
    static var openSourceLicenses: String { s("自由与开源软件使用许可", "Open Source Licenses") }
    static var openSourceLicensesDesc: String {
        s("查看依赖的第三方开源组件与版权声明", "View third-party libraries and copyright notices")
    }
    static var shareOutput: String { s("分享或存储输出文件", "Share Output Files") }
}
