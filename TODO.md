# Livmo Todo List

本文档记录 **Livmo** 当前待处理的缺陷、实机验证项与后续规划，按优先级排列；已完成项统一归档在文末。

---

## P1 — 实机验证与厂商格式扩展

- [ ] **国产厂商格式多机型实测与扩展**（`crates/livmo-core/src/huawei.rs`、`crates/livmo-core/src/vivo.rs`）
  - 补充华为/荣耀（EMUI / HarmonyOS 4–6）、vivo/iQOO 多版本、OPPO/一加（`OpCamera`）实机样本验证，视需求补充 `OpCamera` 目标封装。
- [ ] **实机验证：Android GPS 位置保留与竖屏 AAC 方向**（`LivmoViewModel.kt`、`AndroidMediaTranscoder.kt`）
  - 实机确认 Android 11–15 图库页通过 `MediaStore.setRequireOriginal` 保留照片 EXIF GPS，以及带 LPCM 音频的竖屏 iPhone 实况转 AAC 后画面方向与视频定位正常。
- [ ] **实机验证：iOS 系统相册「分享」实况照片与 iOS 18 唤起**（`ios/ShareExtension/ShareViewController.swift`）
  - 已补充 `PHLivePhoto` 资源提取回退，需实机验证系统相册分享实况与 iOS 18+ 唤起主 App 链路。
- [ ] **实机验证：Android / CLI 竖拍 HEIC → JPEG 方向一致性**（`crates/livmo-core/src/convert.rs`）
  - 用 iPhone 竖拍实况确认 Android 兼容模式与 CLI 转换后无双重旋转。
- [ ] **实机验证：iOS 15 非苹果动态照片音频播放**（`ios/Sources/LivmoApp/Media/AppleMediaTranscoder.swift`）
  - 确认 44.1 kHz AAC-LC + QuickTime `.mov` 重封装在 iOS 15 真机有声播放；如仍失败需在 UI 暴露重封装报错以便定位。

---

## P2 — 测试覆盖与 CI 观察

- [ ] **验证 iOS CI 模拟器单测首跑并扩充单测覆盖**（`.github/workflows/ios.yml`、`release.yml`、`ios/project.yml`）
  - 推送后确认 `xcode-27` 上 `LivmoAppTests` 与 `build-ios-rust.sh --sim` 全绿；视发布耗时评估是否在 `release.yml` 补跑 `xcodebuild test`，并扩充 `LivmoStore` / `AppleMediaTranscoder` / `PhotosGalleryService` 单元测试。
- [ ] **持续跟进 CI OpenBSD 构建稳定性**（`.github/workflows/cli.yml`）
  - 观察 `openbsd-x86_64`（`vmactions/openbsd-vm@v1`）运行稳定性，如出现 VM 卡死则改用交叉编译方案。
- [ ] **评估是否支持 HEIC 直出 Motion Photo v2**（暂缓，`crates/livmo-core/src/heic.rs`、`crates/livmo-core/src/convert.rs`）
  - 多数国产相册对 HEIC Motion Photo v2 兼容性仍有限，单文件动态照片暂保持输出 JPEG。

---

## P3 — 远期规划（暂缓）

- [ ] **WebAssembly 网页版（`crates/livmo-wasm`）与 Tauri v2 桌面端**
  - 从 `crates/livmo-core/src/convert.rs` 抽离纯内存字节接口（`inspect_bytes` / `convert_*_bytes`），通过 `wasm-bindgen` 实现纯浏览器本地转换；兼容模式按需懒加载 `libheif-js` / `ffmpeg.wasm`。

---

## 已完成（Completed）

### 核心引擎 & CLI
- [x] **核心引擎降低内存峰值**：零拷贝 `scan_jpeg_layout`、流式写出与原子落盘（临时文件 + `rename`），CLI 同名冲突自动避让。
- [x] **HEIC → JPEG 方向归一化**：注入 EXIF 前将 `Orientation` 归一化为 `1`，避免双重旋转。
- [x] **`mvhd.next_track_ID = 0xFFFFFFFF` 溢出修复**：基于 `tkhd.track_ID` 最大值 + `saturating_add(1)` 计算新轨道 ID，并补充回归测试。
- [x] **Fragmented MP4（`moof`/`traf`）拦截与 `edts/elst` 偏移校准**：重封装前检测并拒绝分段 MP4（附回归测试）；`mp4_to_live_mov_writer` 与 `inspect_mov` 对齐视频前导空编辑（`media_time == -1`）时间轴偏移。
- [x] **CLI 无 `ffmpeg` 转码回退与老版本检测**：自动回退 `sips` / `heif-convert`，拦截 `ffmpeg < 7.1` 的 512×512 HEIF 分块截断输出。
- [x] **旧版 vivo `.jpg` + `.mp4` 双文件支持**：支持按同名与 `com.android.camera.livephoto` 配对 ID 识别并无损互转。
- [x] **核心引擎安全、定位与边缘缺陷修复**：修复 ISOBMFF/HEIC/华为尾部及 32 位 `stco`/`co64` 整数溢出风险、修正 QuickTime `mp4a` v2 扩展偏移（`72 -> 64`）、重封装保留 `moov/meta` 定位（`location.ISO6709`）与拍摄时间、支持跳过前置空占位 `mdat` 与多 `mdat` 跨度重封装、`heic.rs` 按 `iloc` `construction_method` 正确解析 `idat`/文件偏移、`strip_audio_tracks` 拦截 `moof`、`extract_motion_video` 兼容 Live Photo、XMP 写入合并保留第三方标签（Lightroom/`dc:`/`xmp:`）并防 APP1 超限回退、CLI 混合输入不存在路径显式报错、修复当前目录裸文件名配对、XMP 标签前缀冲突、渐进式 JPEG 多 `0xFF` 回退、`inspect_path` 封面时间戳、`heif-convert` 回退前清理残片及 `--output` 帮助文案。

### Android & iOS 双端
- [x] **Android 定位保留与高危/体验缺陷修复**：图库转换优先走 `MediaStore.setRequireOriginal`（不再在 Android 11+ 绕过直读 FUSE 路径），系统「选照片」导入补充丢 GPS 提示；对齐 `compileSdk`/`targetSdk = 36`；`MediaMuxer` 补齐 `setOrientationHint` + `setLocation`、修复编解码器泄露、修正分块 PCM 时间戳推进与解码器格式变更且不再静默吞掉音频转码错误；修复取消/导入竞态（`importUris` `Mutex` 串行化）、`Surface` 泄露、API 29 删除原文件、多语言拖放权限、API 29–32 `readNBytes` 兼容、图库权限回调、清理缓存保留已转换图库输出、强制重扫等待旧任务退出、仅转换可见选中项并清理过期 `itemBounds`、缩略图缓存区分 `sizePx`、预览提取失败清理残片及 `GalleryScanner` 增量快路径检测。
- [x] **iOS 高危崩溃、安全与体验修复**：`AVAssetWriter.finishWriting` 前校验状态防 OC 异常崩溃、`AppleMediaTranscoder` 改用 GCD `loadValuesAsynchronously` 消除 Swift Concurrency 协作线程池死锁风险、关闭 `livmo://import?batch=` 路径穿越（强制 UUID 校验）、预览 `Task` 取消与临时目录清理、`scanTask`/`conversionTask` token 隔离、导入状态拆为独立 `isImporting`、`PhotosGalleryService.writeAssetResource` 接入 `withTaskCancellationHandler` 取消在途 iCloud 下载、修复有相册权限时旧版 vivo `.jpg` 丢失原 stem 断链、iOS 15 `LegacyPhotosPickerSheet` 临时目录清理、`Package.swift` 弱链接补齐、拖放/`PHPicker` 并发拷贝加锁消除 TOCTOU、`LivmoAppIntents` 文件名净化、`.auto` vivo 路由对齐、`compatMode` 音频无损直通/转码接线与 `IntentFile(fileURL:)` 防大批量 OOM，以及 `release.yml` 补齐 `Info.plist` / `LivmoShareExtension.appex` 校验。
- [x] **本地预编译 FFI 二进制自动同步**：刷新双端预编译库，并在 Gradle `preBuild` 接入增量 `syncRustFfi` 任务（Rust 源码变更时自动重编，否则 0ms 跳过）。
- [x] **代码模块化拆分、多语言与 CI 测试接入**：拆分 Android UI（`GalleryTab.kt`、`ImportTab.kt`、`ConversionDock.kt`、`InspectorPane.kt`、`SettingsScreen.kt`）与 iOS View/ViewModel（`InspectorView.swift`、`MediaTaskItem.swift`、`LivmoStore+ImportAndConvert.swift`）；在 `ios/project.yml` 与 `.github/workflows/ios.yml` 接入 `LivmoAppTests` 模拟器单元测试；补全 iOS 快捷指令中英双语本地化并消除 Gradle 9 `kotlinOptions` 废弃警告。
- [x] **智能互转规则与按钮文案**：iOS（苹果→谷歌，其余→苹果）、Android 通用（谷歌→苹果，其余→谷歌）、vivo/iQOO（新版 vivo→苹果，其余→新版 vivo），底部按钮直接展示实际目标格式。
- [x] **相册扫描与索引优化**：跨目录 `.mov` 裸文件名配对、HEIC 放宽预检、尾部预检扩至 4096 B、Android `ACCESS_MEDIA_LOCATION` + `setRequireOriginal` 保留 GPS、iOS iCloud 原图下载进度与云端未下载不误缓存、双端增量索引缓存升级，以及 iOS/Android 均支持系统相册与照片选择器识别旧版 vivo `.jpg` + `.mp4`。
- [x] **导入与系统集成**：双端拖拽照片/文件导入（Android 主动释放 `DragAndDropPermissions`）、iOS Share Extension 支持 `PHLivePhoto` 提取、双端详情元数据对齐（照片大小/分辨率/HDR 光影状态/视频大小/拍摄时间）。
- [x] **画质、预览与交互**：Android 14+ / iOS 18+ HEIC→JPEG 保留 HDR GainMap、双端无缝预览播放器（轻点播放/停止，图片与视频同尺寸无黑边无闪屏）、iOS 15 浅色背景区分与 `UIRefreshControl` 下拉刷新、iOS 15 音频重采样与 `.mov` 重封装、清除 Swift 6 `#ImplicitStrongCapture` 警告、Android 串行 HEIC 解码控内存、转换后可选清理原图、批量失败一键重试。
- [x] **移动端单元测试**：新增 Android `MediaTaskItemTest`（已接入 Android CI `testReleaseUnitTest`）与 iOS `MediaTaskItemTests`。
