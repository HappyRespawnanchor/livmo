# Livmo 完整开发与架构接手指南（Developer Handover Guide）

本文档面向需要**完全独立理解、修改、构建和发布 Livmo 全栈项目**的开发者。阅读完本文档后，你无需任何外部上下文即可掌握：

- 项目整体架构与跨平台调用关系网
- Rust 核心引擎、CLI、UniFFI 桥接、Android 端、iOS 端每一个源码文件的职责与交互方式
- 完整工具链安装、本地编译、调试与排错命令
- 常见功能修改的“按图索骥”操作手册
- 独立版本管理、GitHub Actions CI/CD 与发版流程
- 踩坑总结与不可破坏的设计红线

---

## 1. 项目总览与架构关系网

**Livmo** 是一个开源的无损双向转换工具，用于在 **Google / Android 动态照片（Motion Photo）**（单文件 `.jpg` / `.heic`，头部带 XMP 元数据、尾部拼接 MP4）与 **Apple 实况照片（Live Photo）**（成对 `.jpg` / `.heic` + QuickTime `.mov`，通过相同 UUID 关联）之间互转。

### 核心架构思想：Rust 单核 + UniFFI 桥接 + 双端原生 UI 壳

项目采用「核心算法只写一份、UI 与系统媒体能力完全原生」的架构：

- **纯 Rust 核心 (`livmo-core`)**：不依赖任何 C 库或系统工具，完成 JPEG/HEIC/EXIF/MakerNote/XMP/ISOBMFF/QuickTime 字节级解析与无损重封装。
- **UniFFI 桥接层 (`livmo-ffi`)**：将 Rust 核心暴露给 Kotlin（JNI `.so`）和 Swift（`XCFramework` `.a`），并通过 **反向回调接口 (`FfiTranscoder`)** 把“可选的 HEIC→JPEG 与 LPCM→AAC 兼容转码”委托给各平台原生编解码器执行（视频流 H.264/HEVC 永远无损直拷）。
- **三端外壳**：
  - **CLI (`livmo-cli`)**：Linux / macOS / Windows 命令行批量工具。
  - **Android (`android/`)**：Kotlin + Jetpack Compose（Material 3 Expressive），通过 `ImageDecoder` + `MediaCodec`/`MediaMuxer` 提供原生兼容转码，接入 MediaStore 与 Photo Picker。
  - **iOS / iPadOS (`ios/`)**：SwiftUI（兼容 iOS 15+，iOS 26+ 自动启用 Liquid Glass），通过 `ImageIO` + `AVFoundation` 提供原生兼容转码，接入 PhotoKit、`ShareExtension` 与 `AppIntents` 快捷指令。

```mermaid
flowchart TB
    subgraph RustWorkspace["Rust Workspace (Cargo.toml, Edition 2024)"]
        CORE["livmo-core\n纯 Rust 解析与无损重封装引擎\n(JPEG / HEIC / EXIF / XMP / ISOBMFF / QuickTime)"]
        CLI["livmo-cli\n命令行入口 (clap + rayon)\n可选 FfmpegTranscoder (-c)"]
        FFI["livmo-ffi\nUniFFI 0.29 桥接层\n导出函数 + FfiTranscoder 回调 trait"]
        CLI --> CORE
        FFI --> CORE
    end

    subgraph AndroidApp["Android App (android/, Kotlin + Compose MD3E)"]
        A_ACT["MainActivity\n入口 / 权限恢复 / 系统分享 Intent"]
        A_VM["LivmoViewModel\n状态机 / 批量转换 / 取消与重试"]
        A_UI["LivmoApp + Theme\n三态自适应布局 / 预览 / 横滑多选"]
        A_MEDIA["GalleryScanner + GalleryIndexCache\nGalleryStorage + AndroidMediaTranscoder"]
        A_ACT --> A_VM
        A_VM --> A_UI
        A_VM --> A_MEDIA
    end

    subgraph IOSApp["iOS / iPadOS App (ios/, SwiftUI + PhotoKit)"]
        I_MAIN["LivmoAppMain\n入口 / URL Scheme / 生命周期"]
        I_STORE["LivmoStore\n状态机 / 批量转换 / 取消与重试"]
        I_VIEWS["LivmoRootView / ImportTabView\nGalleryTabView / SettingsView"]
        I_MEDIA["PhotosGalleryService\nAppleMediaTranscoder"]
        I_EXT["ShareExtension + AppIntents\nApp Group 共享导入 / 快捷指令"]
        I_MAIN --> I_STORE
        I_STORE --> I_VIEWS
        I_STORE --> I_MEDIA
        I_EXT -. "group.com.livmo.app\nlivmo://import?batch=" .-> I_MAIN
        I_EXT --> FFI
    end

    A_VM -->|"JNI liblivmo_ffi.so\n+ uniffi/livmo_ffi/livmo_ffi.kt"| FFI
    A_MEDIA -. "实现 FfiTranscoder" .-> FFI
    I_STORE -->|"LivmoFFI.xcframework\n+ Sources/LivmoFFI/livmo_ffi.swift"| FFI
    I_MEDIA -. "实现 FfiTranscoder" .-> FFI
```

---

## 2. 完整目录与模块关系地图

### 2.1 Rust Workspace（`crates/`）

根目录 `Cargo.toml` 定义了 3 个成员 crate，均使用 Rust Edition 2024，统一版本 `workspace.package.version`（当前 `0.1.0`）。

#### A. `crates/livmo-core`（核心算法引擎）

仅依赖 `thiserror = "2"` 和 `uuid = "1"`，**零系统依赖**：

| 文件 | 职责 | 关键对外能力 / 交互关系 |
| :--- | :--- | :--- |
| `src/lib.rs` | 模块导出入口 | 重新导出 `inspect_path`、`find_live_photo_video_pair`、`motion_to_live*`、`live_to_motion*` 及 `types`/`error` |
| `src/types.rs` | 核心数据结构定义 | `MediaKind`、`ImageFormat`、`MotionPhotoVersion`、`ConvertMode`（`Lossless`/`Compat`）、`ConvertOptions`、`InspectReport`、`LivePhotoOutput`、`MotionPhotoOutput`、`MediaTranscoder` trait |
| `src/error.rs` | 统一错误枚举 | `LivmoError`（IO、解析、格式不支持、配对失败等） |
| `src/convert.rs` | **总编排层** | 串联检测、配对、重封装、转码回调与落盘；暴露 `inspect_path`、`motion_to_live_with_transcoder`、`live_to_motion_with_transcoder` |
| `src/jpeg.rs` | JPEG 段级解析与重写 | 解析 APP1(EXIF/XMP)、APP11、EOI，剥离或拼接尾部 MP4 与 XMP，保留原图字节与 EXIF |
| `src/heic.rs` | HEIC (ISO-BMFF 图像容器) 解析与重写 | 读写 HEIC 中的 EXIF / XMP item、识别/剥离/嵌入 Motion Photo 视频 |
| `src/exif.rs` | EXIF 与 Apple MakerNote 处理 | 读写 TIFF/IFD0/ExifIFD/GPS/IFD1，精准注入或提取 **Apple MakerNote Tag `17` (`0x0011`)**（Live Photo Asset UUID），兼容大/小端与损坏厂商标签 |
| `src/xmp.rs` | XMP 元数据读写 | 解析与生成 Google Motion Photo v1（`GCamera:MotionPhoto` + `Container:Directory`）、旧版 `MicroVideo`（`GCamera:MicroVideoOffset`）及 `PresentationTimestampUs` |
| `src/isobmff.rs` | MP4 / QuickTime 底层 Box 编解码 | 通用 `ftyp`/`moov`/`mdat`/`mvhd`/`tkhd`/`stco`/`co64` 等 Box 构建与偏移修正（chunk offset 重算） |
| `src/mov.rs` | MP4 ↔ QuickTime `.mov` 无损互转 | 在 `ftyp isom` 与 `ftyp qt  ` 之间互转；注入/读取 `com.apple.quicktime.content.identifier` 与 `mebx` `still-image-time` 轨道；检测 LPCM 音频、拦截 Fragmented MP4（`moof`/`traf`）并校准 `edts/elst` 前导偏移 |
| `src/huawei.rs` | 华为/荣耀动态照片支持 | 识别与封装华为/荣耀格式动态照片 |
| `src/vivo.rs` | vivo / iQOO 动态照片支持 | 识别与封装新版 vivo 单文件及旧版 `.jpg` + `.mp4` 双文件动态照片 |
| `tests/roundtrip.rs` | 核心集成测试（18 个用例） | 覆盖 v1/MicroVideo/Samsung SEF/华为/vivo/HEIC/Ultra HDR GainMap/渐进式 JPEG/大小端 EXIF/异常畸形输入/Fragmented MP4 拦截/`edts/elst` 偏移/Compat 音频转码回环 |

#### B. `crates/livmo-cli`（命令行工具）

| 文件 | 职责 |
| :--- | :--- |
| `src/main.rs` | `clap` 命令行解析（支持 `livmo ./dir` 简写、`convert`、`inspect --json`、`to-live`、`to-motion`），利用 `rayon` + `walkdir` 并行批处理 |
| `src/transcode.rs` | 实现 `MediaTranscoder` trait，在 `-c`（`Compat`）模式下调用系统 `PATH` 中的 `ffmpeg` 进行 HEIC→JPEG 或 LPCM→AAC（视频 `-c:v copy`） |
| `src/i18n.rs` | 根据 POSIX `LC_ALL`/`LANG` 自动切换中/英文终端提示 |
| `tests/cli.rs` | 端到端 CLI 集成测试 |

#### C. `crates/livmo-ffi`（UniFFI 跨语言桥接）

| 文件 | 职责 |
| :--- | :--- |
| `src/lib.rs` | 使用 `uniffi::export` 暴露核心 API 与回调 trait，内置 1 个 FFI 往返测试 |
| `src/bin/uniffi-bindgen.rs` | 绑定生成器二进制入口，由构建脚本调用生成 Kotlin 和 Swift 包装代码 |

**对外导出的 FFI 契约（`crates/livmo-ffi/src/lib.rs`）：**

- **函数**：
  - `core_version() -> String`：返回 `Cargo.toml` 中的 Rust 核心版本号（供移动端“关于”页显示）
  - `inspect_file(path: String) -> Result<FfiInspectReport, FfiError>`
  - `find_live_photo_pair(image_path: String) -> Option<String>`
  - `convert_motion_to_live(input_path, output_dir, overwrite, asset_id, mode, transcoder) -> Result<FfiLivePhotoOutput, FfiError>`
  - `convert_live_to_motion(image_path, video_path, output_dir, overwrite, mode, transcoder) -> Result<FfiMotionPhotoOutput, FfiError>`
- **平台回调接口（`#[uniffi::export(callback_interface)]`）**：
  - `trait FfiTranscoder: Send + Sync`
    - `heic_to_jpeg(heic_path: String) -> Result<Vec<u8>, FfiError>`
    - `transcode_audio_to_aac(mp4_bytes: Vec<u8>) -> Result<Vec<u8>, FfiError>`

> **铁律**：永远不要手改自动生成的 `android/app/src/main/java/uniffi/livmo_ffi/livmo_ffi.kt` 和 `ios/Sources/LivmoFFI/livmo_ffi.swift`！修改接口必须编辑 `crates/livmo-ffi/src/lib.rs` 并运行对应脚本重新生成。

---

### 2.2 Android 原生端（`android/`）

- **包名**：`com.livmo.app`
- **SDK 配置**：`minSdk = 29`（Android 10+）、`compileSdk = 36`、`targetSdk = 37`、JVM Target `17`
- **UI 技术栈**：Jetpack Compose（BOM `2025.05.00`）+ Material 3 `1.4.0-alpha14`（Expressive）+ Coroutines + JNA `5.16.0@aar`（UniFFI 运行时）

| 文件路径（相对 `android/app/src/main/`） | 职责 |
| :--- | :--- |
| `AndroidManifest.xml` | 权限声明（`READ_MEDIA_IMAGES`/`VIDEO`、`READ_MEDIA_VISUAL_USER_SELECTED`、`ACCESS_MEDIA_LOCATION`、`READ_EXTERNAL_STORAGE` maxSdk 32）、`FileProvider`、预测性返回（`enableOnBackInvokedCallback="true"`）、`ACTION_SEND` / `ACTION_SEND_MULTIPLE` 分享接收 |
| `java/com/livmo/app/MainActivity.kt` | 应用入口（`launchMode="singleTask"`）；接收外部系统分享 Intent；在 `onResume()` 中同步相册权限状态；挂载 `LivmoTheme` 与 `LivmoApp` |
| `java/com/livmo/app/viewmodel/LivmoViewModel.kt` | **核心状态机（`StateFlow<LivmoUiState>`）**。管理导入队列（含拖拽导入）、相册扫描列表、筛选器、选中状态、批量转换进度（`convertDone`/`convertTotal`）、任务取消（`cancelConversion()`）、单项/批量失败重试、原图清理、权限检查与偏好同步 |
| `java/com/livmo/app/ui/LivmoApp.kt` | **顶层导航与路由**：三态自适应导航（手机竖屏/手机横屏/平板）、顶栏与底部栏挂载 |
| `java/com/livmo/app/ui/ImportTab.kt` | **导入页**：照片/文件导入、拖拽接收、缩略图队列、进度/取消/失败重试与分享 |
| `java/com/livmo/app/ui/GalleryTab.kt` | **相册页**：权限引导、部分授权横幅、筛选与全选、零延迟无震动横滑连选、下拉刷新 |
| `java/com/livmo/app/ui/ConversionDock.kt` | **转换操作栏**：目标格式动态按钮、转换模式与批量操作控制 |
| `java/com/livmo/app/ui/InspectorPane.kt` | **详情面板**：`DynamicPreviewCard`（`VideoView` 动态预览）与元数据展示 |
| `java/com/livmo/app/ui/SettingsScreen.kt` | **设置与开源许可页**：偏好开关、清理缓存、双版本展示与开源许可详情 |
| `app/src/test/java/com/livmo/app/viewmodel/MediaTaskItemTest.kt` | **Android 单元测试**：核心任务模型与状态流转测试（接入 CI `testReleaseUnitTest`） |
| `java/com/livmo/app/ui/theme/Theme.kt` | 翡翠绿品牌色板（`ExpressiveLightColors` / `ExpressiveDarkColors`，显式定义全套 `surfaceContainer*`），可选系统动态取色（默认关闭） |
| `java/com/livmo/app/data/AppPreferences.kt` | `SharedPreferences` 持久化：兼容模式、自动保存相册、主题模式（跟随系统/浅色/深色）、动态取色开关、应用语言（跟随系统/中/英） |
| `java/com/livmo/app/data/OpenSourceLicenses.kt` | 第三方开源组件与版权声明数据 |
| `java/com/livmo/app/media/GalleryScanner.kt` | 查询 `MediaStore` 发现相册中的动态照片与配对视频，结合索引缓存增量扫描 |
| `java/com/livmo/app/media/GalleryIndexCache.kt` | 本地 JSON 扫描索引缓存，避免每次打开相册重复解析文件头 |
| `java/com/livmo/app/media/GalleryStorage.kt` | 使用 `MediaStore` 将转换产物保存到 `Pictures/Livmo` 与 `Movies/Livmo` |
| `java/com/livmo/app/media/AndroidMediaTranscoder.kt` | 实现 UniFFI `FfiTranscoder`：`ImageDecoder` + `Bitmap.compress` 做 HEIC→JPEG；`MediaExtractor` + `MediaCodec` + `MediaMuxer` 做 LPCM→AAC（视频轨道无损直拷） |
| `java/uniffi/livmo_ffi/livmo_ffi.kt` | **自动生成**的 Kotlin UniFFI 绑定 |
| `jniLibs/{arm64-v8a,x86_64}/liblivmo_ffi.so` | **编译产物**，由 `scripts/build-android-rust.sh` 生成 |
| `res/values/strings.xml` & `res/values-zh/strings.xml` | 英文与简体中文字符串资源 |

---

### 2.3 iOS / iPadOS 原生端（`ios/`）

- **Bundle ID**：主应用 `com.livmo.app`，分享扩展 `com.livmo.app.share`
- **App Group**：`group.com.livmo.app`（用于 `ShareExtension` 向主应用传递导入批次）
- **最低系统**：**iOS 15.0**（Swift 5.9），在 iOS 26+ 上通过 `#if compiler(>=6.2)` + `if #available(iOS 26.0, *)` 启用原生 Liquid Glass
- **双工程配置说明**：
  - `ios/project.yml`（**正式发版唯一真相源**）：由 **XcodeGen** 在 macOS / GitHub Actions (`xcode-27`) 上生成 `Livmo.xcodeproj`，包含主应用、`LivmoShareExtension`、`Assets.xcassets`、Entitlements 与 Weak Framework 链接。
  - `ios/Package.swift` + `ios/xtool.yml`：仅用于 Linux 下 `xtool dev build` 快速语法与可用性检查（**严禁使用 `xtool` 产出的 `.ipa` 安装或分发**）。

| 文件路径（相对 `ios/`） | 职责 |
| :--- | :--- |
| `Sources/LivmoApp/LivmoAppMain.swift` | `@main` 入口；初始化 `LivmoStore`；处理 `onOpenURL`（`livmo://import?batch=...` 来自 ShareExtension，或系统“打开方式”文件 URL）；监听 `scenePhase == .active` 自动刷新权限 |
| `Sources/LivmoApp/ViewModel/LivmoStore.swift` | **核心状态机（`@MainActor ObservableObject`）**。管理队列状态、筛选、选中、相册权限、扫描缓存与偏好持久化（`UserDefaults`） |
| `Sources/LivmoApp/ViewModel/LivmoStore+ImportAndConvert.swift` | **导入与转换扩展**：文件/拖拽/App Group 批次导入、批量转换与取消、失败重试、相册导出与原图清理 |
| `Sources/LivmoApp/ViewModel/MediaTaskItem.swift` | **媒体任务模型**：任务状态、目标格式推断与元数据数据结构 |
| `Sources/LivmoApp/Views/LivmoRootView.swift` | 根导航（iPad `NavigationSplitView` / iOS 15 `NavigationView` / iPhone `TabView`）、共用批量操作栏（`LivmoConversionDock`：进度/取消/转换/全部分享）、`StatusBannerBar` 及 Liquid Glass 封装修饰符 |
| `Sources/LivmoApp/Views/InspectorView.swift` | 详情面板（`InspectorPaneView` / `InspectorSheetView`）与**动态预览播放器 (`DynamicPreviewPlayerCard`，`AVKit` `VideoPlayer`)** |
| `Sources/LivmoApp/Views/ImportTabView.swift` | 导入页：`PhotosPicker`（iOS 16+）/ `PHPickerViewController`（iOS 15）、`fileImporter`、拖拽导入、`ImportQueueRow`（`ImageIO` 异步解码缩略图 + `NSCache` + 失败重试按钮） |
| `Sources/LivmoApp/Views/GalleryTabView.swift` | 相册页：权限引导（含跳转系统设置）、`limited` 部分授权独立横幅 + `presentLimitedLibraryPicker`、筛选与全选、**零延迟无震动横滑多选（`DragGesture` + `SwipeMode`）**、下拉刷新 |
| `Sources/LivmoApp/Views/SettingsView.swift` | 设置页：兼容模式、自动保存到相册、主题、语言、重建索引、清缓存、双版本展示（Shell + Rust Core）、开源许可入口 |
| `Sources/LivmoApp/Views/OpenSourceLicensesView.swift` | 开源许可详情视图 |
| `Sources/LivmoApp/Media/PhotosGalleryService.swift` | PhotoKit 封装：增量扫描 `PHAsset`（实况图走零 I/O `.photoLive` 快路径，普通图检查 Motion Photo 尾部，支持旧版 vivo `.jpg+.mp4`）、导出原图与配对 `.mov`（`exportAssetFiles`）、以原生 Live Photo（`PHAssetCreationRequest`）写回系统“照片” |
| `Sources/LivmoApp/Media/AppleMediaTranscoder.swift` | 实现 UniFFI `FfiTranscoder`：`ImageIO`（`CGImageSource`/`CGImageDestination`）做 HEIC→JPEG（iOS 18+ 保留 HDR GainMap）；`AVAssetReader` + `AVAssetWriter` 做 LPCM→AAC（视频透传，iOS 15 重采样为 44.1 kHz AAC-LC + QuickTime `.mov`） |
| `Sources/LivmoApp/Data/L10n.swift` | 运行时即时切换中/英文文案（不依赖重启 App） |
| `Sources/LivmoApp/Data/OpenSourceLicenses.swift` | 第三方开源许可文本 |
| `Sources/LivmoApp/Intents/LivmoAppIntents.swift` | iOS 16+ `AppIntents` 快捷指令：`ConvertToLivePhotoIntent`、`ConvertToMotionPhotoIntent`（中英双语本地化资源见 `Resources/Localizations/{en,zh-Hans}.lproj/Localizable.strings`） |
| `ShareExtension/ShareViewController.swift` | 系统分享菜单扩展：将用户分享的文件复制到 App Group 共享目录并唤起主 App（支持 `PHLivePhoto` 提取回退）；容器不可用时弹窗提示用户 |
| `Tests/LivmoAppTests/MediaTaskItemTests.swift` | iOS 模拟器单元测试（`XCTest`），接入 `ios/project.yml` 与 `.github/workflows/ios.yml` |
| `Sources/LivmoFFI/livmo_ffi.swift` & `Frameworks/LivmoFFI.xcframework` | **自动生成**的 Swift UniFFI 绑定与静态库框架 |
| `Info.plist` & `ShareExtension/Info.plist` | 权限文案、URL Scheme、文件类型关联、`PHPhotoLibraryPreventAutomaticLimitedAccessAlert = true` |

---

## 3. 核心转换管线与数据流

### 3.1 转换方向与数据流

```mermaid
sequenceDiagram
    participant UI as Android/iOS UI
    participant VM as ViewModel / LivmoStore
    participant FFI as livmo-ffi (UniFFI)
    participant Core as livmo-core
    participant TC as Platform Transcoder

    UI->>VM: 点击“开始转换” / “重试”
    VM->>VM: 创建单个协程/Task，重置 convertDone / convertTotal
    loop 遍历选中的可转换项（每项前检查取消状态）
        VM->>FFI: convert_motion_to_live / convert_live_to_motion(mode, transcoder)
        FFI->>Core: motion_to_live_with_transcoder / live_to_motion_with_transcoder
        alt Compat 模式且存在 HEIC 或 LPCM 音频
            Core->>FFI: 回调 MediaTranscoder
            FFI->>TC: heic_to_jpeg() / transcode_audio_to_aac()
            TC-->>FFI: 返回 JPEG / AAC MP4 字节（视频无损直拷）
            FFI-->>Core: 返回适配结果
        end
        Core-->>FFI: 输出文件路径 (.jpg/.heic + .mov 或 Motion .jpg)
        FFI-->>VM: FfiLivePhotoOutput / FfiMotionPhotoOutput
        opt 开启“自动保存到相册”
            VM->>VM: Android MediaStore / iOS PHAssetCreationRequest 写入相册
        end
        VM->>UI: 更新条目状态(.done/.failed) 与 convertDone += 1
    end
```

### 3.2 关键技术细节

1. **Motion Photo → Live Photo**：
   - 解析 XMP（`GCamera:MotionPhoto` + `Container:Directory`、旧版 `MicroVideoOffset` 或 Samsung SEF `MotionPhoto_Data`），定位并提取尾部 MP4。
   - 重封装为 QuickTime `.mov`（`ftyp qt  `），注入 `com.apple.quicktime.content.identifier`（UUID）和同步的 `mebx` `com.apple.quicktime.still-image-time` 元数据轨。
   - 向静态图 EXIF Apple MakerNote Tag `0x0011` 写入相同 UUID，剥离 Motion Photo XMP，保留原有 EXIF/GPS 信息。
2. **Live Photo → Motion Photo**：
   - 通过 Apple MakerNote UUID 或同目录同名文件自动配对 `.mov`。
   - 将 QuickTime `.mov` 清洗并重封装为标准 MP4（`ftyp isom`，剔除 Apple 私有元轨道）。
   - 在 `Compat` 模式下，如遇 HEIC 原图或 LPCM 音频则回调平台转码器；视频流始终无损直拷。
   - 拼接 MP4 并写入标准 Motion Photo v1 XMP（含 `PresentationTimestampUs`）。
3. **跨系统显示提示**：
   - iOS“照片”无法播放安卓 Motion Photo（静态显示属正常），转换回 Live Photo 后可正常动态播放；反之亦然。双端在相册页均保留了明确说明，并在详情页内置了**应用内动态预览播放器**直接播放嵌入视频流。
4. **iOS 隐私与部分授权**：
   - `ios/Info.plist` 设置了 `PHPhotoLibraryPreventAutomaticLimitedAccessAlert = true`，彻底阻止系统在启动时反复弹出“Livmo 想要访问您的更多照片”提示框；用户仅在主动点击部分授权横幅上的“添加照片”时才拉起系统选图器。

---

## 4. 开发工具链与环境清单

| 平台 | 必需工具 | 版本 / 说明 |
| :--- | :--- | :--- |
| **通用 / Rust Core & CLI** | `rustup`、`cargo` | Rust **1.85+**（Edition 2024），`clippy` |
| **CLI 兼容模式（可选）** | `ffmpeg` | 仅在运行 `livmo -c` 时需要；无损模式零依赖 |
| **Android** | Rust targets | `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android` |
| **Android** | JDK | **JDK 17 或 JDK 21**（勿用 JDK 27，否则 `jlink` 转换 `android-36` 模块会报错） |
| **Android** | Android SDK & NDK | Platform `android-36`、Build-Tools `35.0.0`、NDK `28.x`（如 `28.2.13676358`） |
| **Android** | Gradle | **Gradle 9.5.0**（可用系统 `gradle` 或 Gradle Wrapper） |
| **iOS（正式构建，macOS）** | macOS + Xcode | **Xcode 26+**（`xcode-27` / 含 iOS 26 SDK，以编译 Liquid Glass），`xcodebuild` |
| **iOS（正式构建，macOS）** | XcodeGen + Rust target | `brew install xcodegen`；`rustup target add aarch64-apple-ios` |
| **iOS（Linux 仅语法检查）** | `swiftly` + `xtool` | 可选，仅用于 Linux 下运行 `xtool dev build` 做编译/类型/iOS 15 可用性检查，**不用于打包 IPA** |

### 4.1 推荐 IDE 与编辑器组合

项目横跨 Rust + Android (Kotlin/Compose) + iOS (SwiftUI)，建议按职责搭配使用：

| 开发场景 | 推荐工具 | 关键插件 / 配置 |
| :--- | :--- | :--- |
| **日常主力（Rust 核心 / CLI / FFI / 全局联调）** | **VS Code / Antigravity / Cursor**（或 **RustRover**） | 安装 **`rust-analyzer`**、**`Even Better TOML`**；若同时在 Linux 看 Swift，可装官方 **`Swift`** 扩展配合本机 `swiftly` 工具链跳转 `livmo_ffi.swift` |
| **Android UI（Compose）/ 相册 / 真机调试** | **Android Studio** | Gradle JDK 设为 **JDK 17 / 21**，支持 Compose `@Preview`、`strings.xml` 资源跳转与 Logcat 调试 |
| **iOS SwiftUI / PhotoKit / 真机调试** | **macOS Xcode**（Linux 下用编辑器 + `xtool dev build`） | macOS 上运行 `cd ios && xcodegen generate` 后打开 `Livmo.xcodeproj` 即可真机调试与预览 |

---

## 5. 本地构建、测试与调试指南

### 5.1 Rust 核心、CLI 与 FFI 测试（及交叉编译）

> **Linux 提示**：若本机 `PATH` 中 `swiftly` 的 `ld.lld` 优先级高于系统 `ld`，运行 `cargo` 命令时需加上 `LD_LIBRARY_PATH="$HOME/.local/share/swiftly/lib"`（否则会提示缺少 `libxml2.so.2`）。

```bash
# 运行全部 22 个工作区测试（livmo-core 18 + livmo-cli 3 + livmo-ffi 1）
cargo test --workspace

# 离线环境可加 --offline
cargo test --workspace --offline

# 静态代码检查（CI 强制门禁）
cargo clippy --workspace --all-targets -- -D warnings

# 构建本机 Release CLI 二进制（产物：target/release/livmo）
cargo build --release -p livmo-cli

# 使用 cross 进行多平台交叉编译（目标镜像配置见根目录 Cross.toml）
cross build --release -p livmo-cli --target x86_64-unknown-linux-musl
cross build --release -p livmo-cli --target aarch64-unknown-linux-musl
```

### 5.2 重新编译 Rust 原生库与重新生成 UniFFI 绑定

当你修改了 `crates/livmo-core` 或 `crates/livmo-ffi` 后，必须更新移动端的原生库与绑定代码：

- **更新 Android `.so` 与 Kotlin 绑定**：
  ```bash
  # 可选：离线构建加 CARGO_EXTRA_FLAGS=--offline
  ./scripts/build-android-rust.sh
  ```
  产物位置（4-ABI）：
  - `android/app/src/main/jniLibs/arm64-v8a/liblivmo_ffi.so`
  - `android/app/src/main/jniLibs/armeabi-v7a/liblivmo_ffi.so`
  - `android/app/src/main/jniLibs/x86_64/liblivmo_ffi.so`
  - `android/app/src/main/jniLibs/x86/liblivmo_ffi.so`
  - `android/app/src/main/java/uniffi/livmo_ffi/livmo_ffi.kt`

- **更新 iOS `XCFramework` 与 Swift 绑定**：
  ```bash
  # 仅真机 arm64（默认）
  ./scripts/build-ios-rust.sh

  # 如需同时在 macOS 模拟器运行，追加 --sim
  ./scripts/build-ios-rust.sh --sim
  ```
  产物位置：
  - `ios/Frameworks/LivmoFFI.xcframework`
  - `ios/Sources/LivmoFFI/livmo_ffi.swift`
  - `ios/Frameworks/headers/{livmo_ffiFFI.h,module.modulemap}`

### 5.3 构建 Android APK

```bash
# 若系统默认 JDK 不是 17/21（如 JDK 27），需显式指定 JAVA_HOME：
export JAVA_HOME=/usr/lib/jvm/liberica-jdk-21-full

# Debug 包
gradle -p android assembleDebug
# 产物：android/app/build/outputs/apk/debug/app-debug.apk

# 单元测试 + Release 包（开启 R8 混淆压缩与资源裁剪，约 5 MB，带确定性签名；preBuild 前会自动增量检查并同步 Rust FFI）
gradle -p android testReleaseUnitTest assembleRelease
# 产物：android/app/build/outputs/apk/release/app-release.apk
```

**Android 签名说明（`android/app/build.gradle.kts`）**：
- 若设置了环境变量 `LIVMO_KEYSTORE_PATH`、`LIVMO_KEYSTORE_PASSWORD`、`LIVMO_KEY_ALIAS`、`LIVMO_KEY_PASSWORD`，使用自定义正式证书签名（个人本地密钥保存在 `~/.android/livmo-release.jks`，绝不提交到仓库）。
- 未设置上述环境变量时（例如 PR 构建或本地快速打包），自动回退到本机默认 `debug` 签名。

### 5.4 构建 iOS App / 无签名 IPA

- **方式 A：macOS + Xcode 26（正式方式，与 CI 完全一致）**
  ```bash
  ./scripts/build-ios-rust.sh
  cd ios
  xcodegen generate
  # 可直接 open Livmo.xcodeproj 用 Xcode 调试，或命令行归档无签名 IPA：
  xcodebuild -project Livmo.xcodeproj -scheme Livmo -configuration Release -sdk iphoneos \
    -archivePath build/Livmo.xcarchive archive \
    CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""

  mkdir -p build/ipa/Payload
  cp -R build/Livmo.xcarchive/Products/Applications/*.app build/ipa/Payload/
  (cd build/ipa && zip -r ../Livmo-ios-unsigned.ipa Payload)
  # 产物：ios/build/Livmo-ios-unsigned.ipa（适用于 LiveContainer / AltStore / SideStore / TrollStore）
  ```

- **方式 B：Linux 下快速 Swift 语法与 iOS 15 可用性检查（仅检查，勿打包 IPA）**
  ```bash
  cd ios && LD_LIBRARY_PATH="$HOME/.local/share/swiftly/lib" \
    PATH="$HOME/.local/share/swiftly/bin:$HOME/.local/bin:$PATH" \
    xtool dev build
  ```

---

## 6. 高频修改场景手册（改功能该动哪些文件）

| 你的需求 | 需要修改的文件 | 改完后的验证命令 |
| :--- | :--- | :--- |
| **修复解析/重封装 Bug 或支持新厂商动态照片格式** | `crates/livmo-core/src/{jpeg,heic,exif,xmp,isobmff,mov,convert}.rs` + `tests/roundtrip.rs` | `cargo test --workspace`；若要同步到手机再跑 `build-android-rust.sh` / `build-ios-rust.sh` |
| **新增跨端 FFI 方法或字段** | 1. `crates/livmo-ffi/src/lib.rs`<br>2. 运行两个 `build-*-rust.sh` 脚本自动刷新绑定<br>3. 在 `LivmoViewModel.kt` 和 `LivmoStore.swift` 中调用新接口 | `cargo test --workspace` + 双端编译 |
| **新增或修改界面文案 / 多语言** | Android：`android/app/src/main/res/values/strings.xml` 与 `values-zh/strings.xml`<br>iOS：`ios/Sources/LivmoApp/Data/L10n.swift` | 双端编译 |
| **修改导入页 / 相册页 / 详情页 / 设置页 UI** | Android：`ui/{LivmoApp,ImportTab,GalleryTab,ConversionDock,InspectorPane,SettingsScreen}.kt` + `LivmoViewModel.kt`<br>iOS：`Views/{LivmoRootView,ImportTabView,GalleryTabView,InspectorView,SettingsView}.swift` + `ViewModel/{LivmoStore,LivmoStore+ImportAndConvert,MediaTaskItem}.swift` | `gradle -p android testReleaseUnitTest assembleRelease` + `xcodebuild` / `xtool dev build` |
| **调整品牌配色或更换 Logo** | 源文件：`assets/logo.svg` / `logo.png`<br>Android：`ui/theme/Theme.kt` + `res/mipmap-*`<br>iOS：`Resources/Assets.xcassets/{AccentColor.colorset,AppIcon.appiconset}` | 双端编译并实机检查深/浅色对比度 |
| **新增 iOS 系统框架依赖** | **同时更新** `ios/project.yml`（`OTHER_LDFLAGS`）和 `ios/Package.swift`（`linkerSettings`） | `xcodegen generate` + 构建验证 |
| **升级版本号** | 见下方第 7 节（各端独立版本号） | 打对应前缀的 Git Tag 触发自动发布 |

---

## 7. 独立版本策略与 CI/CD 发布体系

### 7.1 三端独立版本号

核心引擎与双端外壳**完全解耦**，可独立发版，双端「设置 → 关于」均会同时展示 `壳版本` 与 `Rust 核心版本`：

| 模块 | 版本号定义文件 | 触发发布的 Git Tag |
| :--- | :--- | :--- |
| **Rust Core & CLI** | `Cargo.toml` (`workspace.package.version`) | `core-v*`（如 `core-v0.2.0`） |
| **Android 壳** | `android/app/build.gradle.kts` (`versionName` / `versionCode`) | `android-v*`（如 `android-v0.1.1`） |
| **iOS 壳** | `ios/project.yml` (`MARKETING_VERSION` / `CURRENT_PROJECT_VERSION`) | `ios-v*`（如 `ios-v0.1.1`） |
| **全平台联合发布** | 按需更新以上文件 | `v*`（如 `v0.2.0`，同时构建并发布三端产物） |

### 7.2 GitHub Actions 工作流（`.github/workflows/`）

| 工作流文件 | 触发时机 | 运行环境与作用 |
| :--- | :--- | :--- |
| `cli.yml` | push / PR / 手动 | 运行 `cargo test` + `clippy`，编译 Linux (`x86_64`)、macOS (`aarch64`)、Windows (`x86_64`) CLI 二进制 |
| `android.yml` | push / PR / 手动 | 编译 Rust JNI `.so`、运行 `testReleaseUnitTest` 并构建 Android APK 产物 |
| `ios.yml` | push / PR / 手动 | 在 **`xcode-27`**（最新正式版 Xcode）上编译 XCFramework（含 `--sim`）、运行 `xcodegen generate`、`LivmoAppTests` 模拟器单元测试与 `xcodebuild archive`，校验主 App 与 `ShareExtension` 的 `Info.plist` 完整性后打包 `Livmo-ios-unsigned.ipa` |
| `release.yml` | 推送 `v*` / `core-v*` / `android-v*` / `ios-v*` Tag 或手动 | 按 Tag 前缀按需编译对应平台并自动创建 GitHub Release 上传全部产物 |

**Android Release 签名 GitHub Secrets（发版必需）**：
在仓库 Settings → Secrets and variables → Actions 中配置 `ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`；`release.yml` 会在缺少 `ANDROID_KEYSTORE_BASE64` 时直接报错阻断，防止误发出测试签名的正式包。

**发布示例**：
```bash
# 例如仅发布一个 Android 新版本：
# 1. 修改 android/app/build.gradle.kts 中的 versionCode 和 versionName
# 2. 提交并打 tag：
git commit -am "chore(android): bump version to 0.1.1"
git tag android-v0.1.1
git push origin main --tags
```

---

## 8. 关键架构红线与踩坑备忘录（必读）

以下是开发过程中已经踩过并修复的真实坑点，后续维护请务必遵守：

1. **XcodeGen 严禁使用 `info: { path: ... }`**：
   - 在 `ios/project.yml` 中如果写了 `info:` 块，XcodeGen 会重写覆盖 `Info.plist`，导致 `UILaunchScreen`、`NSPhotoLibraryUsageDescription`、`NSExtension` 全部丢失，App 闪退或无法安装。
   - 必须保持 `GENERATE_INFOPLIST_FILE: NO` + `INFOPLIST_FILE: Info.plist`（及 `ShareExtension/Info.plist`）。
2. **iOS 15.0 最低版本兼容红线**：
   - 禁止在 `Text` 上直接链式调用 `.fontWeight(.semibold)`（iOS 16+ API），统一写成 `.font(.caption.weight(.semibold))`。
   - 禁止使用 2 参数 `.onChange(of:) { old, new in }`（iOS 17+），统一使用 1 参数 `.onChange(of:) { _ in }`。
   - `NavigationStack`、`PhotosPicker`、`ShareLink`、`AppIntents` 必须用 `if #available(iOS 16.0, *)` 包裹，并在 `ios/project.yml` 中保持 `-weak_framework` 链接。
   - `ToolbarItem` 位置统一用 `.navigationBarLeading` / `.navigationBarTrailing`，不要在 `ToolbarContentBuilder` 中写复杂条件 `if` 分支。
3. **iOS 26 Liquid Glass 条件编译红线**：
   - 所有 iOS 26 新 API（`GlassEffectContainer`、`.glassEffect`、`.glass`、`.glassProminent`、`.sharedBackgroundVisibility`）必须双重保护：`#if compiler(>=6.2)` + `if #available(iOS 26.0, *)`。
   - 深色模式 `AccentColor` 保持 `#0D9468`（深翡翠绿），不要改成过亮的薄荷绿，否则 `.glassProminent` 上的白色按钮文字会失去对比度。
4. **Android Material 3 1.4.0 表面色板红线**：
   - `AppPreferences.kt` 中 `dynamicColor` 默认为 `false`（默认展示品牌翡翠绿）。
   - `Theme.kt` 的 `ExpressiveLightColors` / `ExpressiveDarkColors` 必须显式指定 `surfaceContainerLowest` 至 `surfaceContainerHighest`、`surfaceDim`、`surfaceBright`、`outline`、`outlineVariant`，缺省会导致 M3 1.4.0 回退到粉紫色默认表面底色。
5. **Android 三态自适应布局不要破坏**：
   - 手机竖屏（底部 `NavigationBar` + 底部无操作按钮时 `12.dp` 间距防贴边）、手机横屏（`maxWidth >= 600.dp && maxHeight < 480.dp`，左侧 `NavigationRail` + `232.dp` 控制栏 + `displayCutout` 避让）、平板（`minOf(maxWidth, maxHeight) >= 600.dp`，常驻右侧详情分栏）。
6. **下拉刷新防抖动红线**：
   - 切勿在相册 `ScrollView` / `LazyVerticalGrid` 上方动态插入或移除线性进度条来表示下拉刷新，否则列表高度突变会导致严重跳动；统一交由 `.refreshable` / `PullToRefreshBox` 原生刷新控件处理。
7. **不要手改 UniFFI 生成文件 & 不要分发 `xtool` 产物**：
   - UniFFI 生成文件随时会被脚本覆盖；
   - `xtool` 仅作 Linux 下快速 Swift 语法验证，正式 iOS `.ipa` 永远以 macOS Xcode 26 / GitHub Actions `ios.yml` 构建结果为准。
