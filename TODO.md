# Livmo Todo List

本文档记录 **Livmo** 当前待处理的缺陷、实机验证项与后续规划，按优先级排列；已完成项统一归档在文末。

---

## P1 — 实机验证与厂商格式扩展

- [ ] **国产厂商格式多机型实测与扩展**（`crates/livmo-core/src/huawei.rs`、`crates/livmo-core/src/vivo.rs`）
  - 补充华为/荣耀（EMUI / HarmonyOS 4–6）、vivo/iQOO 多版本、OPPO/一加（`OpCamera`）实机样本验证，视需求补充 `OpCamera` 目标封装。
- [ ] **实机验证：iOS 系统相册「分享」实况照片与 iOS 18 唤起**（`ios/ShareExtension/ShareViewController.swift`）
  - 验证系统相册分享实况时是否只拿到静态图（若仅声明 `UTType.image` 或 live-photo bundle，需补充配对视频提取）。
  - 验证 iOS 18+ Share Extension 唤起主 App 与 `SharedInbox` 清理行为。
- [ ] **实机验证：Android / CLI 竖拍 HEIC → JPEG 方向一致性**（`crates/livmo-core/src/convert.rs`）
  - 用 iPhone 竖拍实况确认 Android 兼容模式与 CLI 转换后无双重旋转。

---

## P2 — 引擎健壮性、代码质量与 CI

- [ ] **Fragmented MP4 与音轨 `edts/elst` 偏移校准**（`crates/livmo-core/src/mov.rs`）
  - 改善带前导空编辑音频的 `still-image-time` 同步精度，并对 `moof`/`traf` 分段 MP4 提供更明确的探测与提示。
- [ ] **清理 iOS Swift 6 编译警告**（`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift`）
  - 消除 `reportProgress` 闭包的 `#ImplicitStrongCapture` 警告；在 `.github/workflows/ios.yml` 中接入 `LivmoAppTests` 单元测试运行。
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
- [x] **CLI 无 `ffmpeg` 转码回退与老版本检测**：自动回退 `sips` / `heif-convert`，拦截 `ffmpeg < 7.1` 的 512×512 HEIF 分块截断输出。
- [x] **旧版 vivo `.jpg` + `.mp4` 双文件支持**：支持按同名与 `com.android.camera.livephoto` 配对 ID 识别并无损互转。

### Android & iOS 双端
- [x] **智能互转规则与按钮文案**：iOS（苹果→谷歌，其余→苹果）、Android 通用（谷歌→苹果，其余→谷歌）、vivo/iQOO（新版 vivo→苹果，其余→新版 vivo），底部按钮直接展示实际目标格式。
- [x] **相册扫描与索引优化**：跨目录 `.mov` 裸文件名配对、HEIC 放宽预检、尾部预检扩至 4096 B、Android `ACCESS_MEDIA_LOCATION` + `setRequireOriginal` 保留 GPS、iOS iCloud 原图下载进度与云端未下载不误缓存、双端增量索引缓存升级，以及 iOS/Android 均支持系统相册与照片选择器识别旧版 vivo `.jpg` + `.mp4`。
- [x] **画质与相册集成**：Android 14+ / iOS 18+ HEIC→JPEG 保留 HDR GainMap、Android MediaStore 保留原拍摄时间、Android 串行 HEIC 解码控内存、双端预览卡片动态播放 + 下方 HDR 提示、转换后可选清理原图、批量失败一键重试。
- [x] **界面与交互修复**：单选底部悬浮转换栏、iOS 15 悬浮栏按钮对齐与实况照片详情补全、Android `ModalBottomSheet` 快速上滑防无动画关闭、iOS 主线程 I/O 移至后台与快捷指令多格式支持、Android 预览缓存归并清理。
- [x] **移动端单元测试**：新增 Android `MediaTaskItemTest`（已接入 Android CI `testReleaseUnitTest`）与 iOS `MediaTaskItemTests`。
