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
    static var tagline: String { s("实况与动态照片无损互转", "Live & Motion Photo Converter") }

    static var tabImport: String { s("导入", "Import") }
    static var tabGallery: String { s("相册", "Gallery") }

    static var pickPhotos: String { s("选照片", "Photos") }
    static var pickFiles: String { s("选文件", "Files") }
    static var convertNow: String { s("开始转换", "Convert") }
    static var removeDone: String { s("移除已完成", "Remove Done") }
    static var clearQueue: String { s("清空列表", "Clear List") }

    static var activeModeCompat: String { s("兼容模式", "Compat") }
    static var activeModeLossless: String { s("无损原样", "Lossless") }
    static var activeSaveOn: String { s("自动存相册", "Save to Photos") }
    static var activeSaveOff: String { s("仅导出文件", "Files Only") }

    static var outputLabel: String { s("转换为", "Convert to") }

    static var emptyTitle: String { s("导入要转换的实况或动态照片", "Import Live or Motion Photos") }
    static var emptyDesc: String {
        s(
            "点上方“选照片”可从相册导入苹果实况、谷歌/小米/OPPO、华为或 vivo 动态照片；若导入散装的 .jpg/.heic + .mov 文件对，请用“选文件”（支持任意顺序自动配对）。",
            "Tap \"Photos\" for Live or Motion Photos from your library, or \"Files\" for standalone (.jpg/.heic + .mov) pairs in any order."
        )
    }
    static var inspectorEmpty: String { s("选择一项以播放动态预览、查看元数据或导出结果。", "Select an item to play preview, view metadata, or share outputs.") }

    static var galleryPermTitle: String { s("自动扫描相册中的动态照片", "Scan Photos for Dynamic Photos") }
    static var galleryPermDesc: String {
        s(
            "授权访问系统相册后，可自动识别苹果实况照片、谷歌/小米/OPPO 动态照片、华为动态照片与 vivo 动态照片；不想授权也可在“导入”页手动选取。",
            "Allow Photos access to automatically find Apple Live, Google/Xiaomi, Huawei, and vivo Dynamic Photos, or use the Import tab manually."
        )
    }
    static var galleryGrantScan: String { s("授权并扫描相册", "Allow & Scan Photos") }
    static var galleryDeniedDesc: String {
        s(
            "你之前已拒绝访问系统相册。请前往系统“设置 → Livmo → 照片”开启完全访问权限，开启后切回应用即可自动扫描。",
            "Photos access was denied. Enable Full Access in Settings → Livmo → Photos, then return to the app."
        )
    }
    static var openSystemSettings: String { s("前往系统设置开启", "Open Settings") }
    static var partialAccessHint: String { s("当前仅授权访问部分照片（建议开启完全访问以确保正常写入实况照片）", "Limited photo access (Full Access recommended for saving Live Photos)") }
    static var addMorePhotos: String { s("添加照片", "Add Photos") }
    static var galleryGoImport: String { s("去手动导入", "Use Manual Import") }
    static var galleryScanning: String { s("正在扫描相册…", "Scanning library…") }
    static var galleryEmptyResult: String {
        s("当前筛选下暂无动态照片，可切换上方分类或下拉重新扫描。", "No matching photos in this filter. Switch filter above or pull down to rescan.")
    }

    static var filterAll: String { s("全部", "All") }
    static var filterLive: String { s("苹果实况", "Apple Live") }
    static var filterGoogleMotion: String { s("谷歌/通用", "Google / Generic") }
    static var filterHuawei: String { s("华为动态", "Huawei") }
    static var filterVivo: String { s("vivo 动态", "vivo") }

    static var selectMode: String { s("选择", "Select") }
    static var doneAction: String { s("完成", "Done") }
    static var selectAll: String { s("全选", "Select All") }
    static var deselectAll: String { s("取消全选", "Deselect All") }
    static var cancel: String { s("取消", "Cancel") }
    static var retry: String { s("重试", "Retry") }
    static var shareAllOutputs: String { s("分享结果", "Share") }
    static var previewPlay: String { s("播放动态预览", "Play Dynamic Preview") }
    static var previewReplay: String { s("重播", "Replay") }

    static func gallerySelectionSummary(selected: Int, total: Int, isSelecting: Bool) -> String {
        if !isSelecting {
            return s("共 \(total) 张动态照片 · 点击预览，点「选择」批量转换", "\(total) items · Tap to preview, or tap Select")
        }
        if selected == 0 {
            return s("共 \(total) 张 · 点击或横滑跨行多选", "\(total) items · Tap or swipe across rows to select")
        }
        return s("已选 \(selected) / \(total) 张", "\(selected) / \(total) selected")
    }

    static func importQueueSummary(total: Int, ready: Int) -> String {
        if ready == 0 {
            return s("队列共 \(total) 项", "\(total) item(s) in queue")
        }
        return s("共 \(total) 项 · \(ready) 项待转换", "\(total) item(s) · \(ready) ready")
    }

    static func convertButtonTitle(targetLabel: String, count: Int) -> String {
        s("转为\(targetLabel) (\(count))", "Convert to \(targetLabel) (\(count))")
    }

    static var selectHintForConvert: String {
        s("点击上方照片勾选后即可批量转换", "Tap photos above to select for conversion")
    }

    static var playbackTipIos: String {
        s(
            "提示：苹果“照片”原生仅支持播放苹果实况照片；谷歌/小米、华为、vivo 动态照片在苹果相册中显示为静态图属正常现象（可在 Livmo 内点击播放图标预览，或转为苹果实况后在系统相册播放）。",
            "Tip: Apple Photos only plays Apple Live Photos natively. Google, Huawei, and vivo Dynamic Photos appear still in Apple Photos—tap the play icon in Livmo to preview, or convert them to Apple Live Photos."
        )
    }

    static var kindMotion: String { s("谷歌/通用动态", "Google Motion") }
    static var kindHuaweiLive: String { s("华为动态照片", "Huawei Dynamic") }
    static var kindVivoLive: String { s("新版 vivo 动态", "vivo Live (New)") }
    static var kindVivoLegacy: String { s("旧版 vivo 动态", "vivo Live (Legacy)") }
    static var kindLive: String { s("苹果实况照片", "Apple Live") }
    static var kindStill: String { s("普通照片", "Still Photo") }
    static var kindVideo: String { s("视频", "Video") }

    static var settingsTitle: String { s("设置", "Settings") }
    static var sectionConversion: String { s("转换偏好", "Conversion") }
    static var targetFormatTitle: String { s("默认输出格式", "Default Target Format") }
    static var targetFormatAuto: String { s("智能互转", "Smart Auto") }
    static var targetFormatLive: String { s("苹果实况照片", "Apple Live") }
    static var targetFormatMotion: String { s("谷歌/通用动态", "Google Motion") }
    static var targetFormatHuawei: String { s("华为动态照片", "Huawei Dynamic") }
    static var targetFormatVivo: String { s("新版 vivo 动态", "vivo Live (New)") }
    static var compatMode: String { s("兼容模式", "Compatibility Mode") }
    static var compatSubtitle: String {
        s("自动适配 HEIC 图片与特殊音频编码（视频流 100% 无损直拷）", "Adapt HEIC & incompatible audio via ImageIO/AVFoundation (video copied bit-exact)")
    }
    static var autoSaveGallery: String { s("自动存入系统相册", "Save to Photos") }
    static var autoSaveSubtitle: String {
        s("转换完成后自动写入系统“照片”图库（苹果实况以原生 Live Photo 入库）", "Automatically save converted files to Apple Photos")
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
