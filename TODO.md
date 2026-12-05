# Livmo Todo List

本文档记录 **Livmo** 当前已识别的缺陷、体验优化点与后续迭代计划，按 **严重程度与投入产出比** 划分优先级。

---

## P0 — 稳定性与高频体验问题

- [ ] **iOS iCloud 原图拉取进度与缓存修正**（`ios/Sources/LivmoApp/Media/PhotosGalleryService.swift`、`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift`）
  - 导出阶段绑定 `PHAssetResourceRequestOptions.progressHandler`，在转换进度栏提示「正在从 iCloud 下载…」。
  - 后台扫描预检（`isNetworkAccessAllowed = false`）遇到未下载到本地的云端图片时，避免永久缓存为 `still`，防止后续下载到本地后因 `modificationDate` 未变化而漏扫。
- [ ] **Android 预览临时缓存归并清理**（`android/app/src/main/java/com/livmo/app/ui/LivmoApp.kt`、`android/app/src/main/java/com/livmo/app/viewmodel/LivmoViewModel.kt`）
  - 将 `resolvePreviewVideoUri` 生成的 `preview_v3_*.mp4` 统一移入 `workRoot`（`livmo_work/preview_cache/`），纳入「清理临时缓存」与 24 小时自动清理。
- [ ] **双端批量失败一键重试**（`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift`、`android/app/src/main/java/com/livmo/app/viewmodel/LivmoViewModel.kt`）
  - 批量转换存在失败项时，在状态提示条增加 **「重试失败项」** 快捷按钮。
- [ ] **核心引擎降低内存峰值**（`crates/livmo-core/src/convert.rs`、`crates/livmo-core/src/mov.rs`）
  - 优化 `inspect_path`、`extract_motion_video` 与转换过程中的大字节缓冲区复用，降低低内存设备（如 iPhone 7 Plus）批量处理高码率 4K 实况时的 OOM 风险。

---

## P1 — 格式兼容与交互完善

- [ ] **iOS 快捷指令补全 & 临时目录清理**（`ios/Sources/LivmoApp/Intents/LivmoAppIntents.swift`）
  - 为 `ConvertToMotionPhotoIntent` 增加目标格式参数（Google / 华为 / vivo）。
  - 执行完成后清理 `livmo_shortcut_*` 临时目录。
- [ ] **Android MediaStore 保留原图拍摄时间**（`android/app/src/main/java/com/livmo/app/media/GalleryStorage.kt`）
  - 写入相册时补充 `MediaStore.MediaColumns.DATE_TAKEN` / `DATE_ADDED`，确保在各类国产系统相册中按原拍摄时间排序。
- [ ] **Android 14+ HEIC → JPEG 保留 HDR GainMap**（`android/app/src/main/java/com/livmo/app/media/AndroidMediaTranscoder.kt`）
  - 在 Android 14+（API 34+）通过 `Bitmap.getGainmap()` 读取并编码 Ultra HDR GainMap JPEG（对齐 iOS 18 `kCGImageDestinationPreserveGainMap`）。
- [ ] **国产厂商格式多机型实测与扩展**（`crates/livmo-core/src/huawei.rs`、`crates/livmo-core/src/vivo.rs`）
  - 补充华为/荣耀（EMUI / HarmonyOS 4–6）、vivo/iQOO 多版本、OPPO/一加（`OpCamera`）实机样本验证，视需求补充 `OpCamera` 目标封装。
- [ ] **转换后可选清理原图**（双端相册页）
  - 在自动存入相册后提供可选的「删除原图」系统确认流程（`PHPhotoLibrary.performChanges` / `MediaStore.createDeleteRequest`），减少重复照片堆积。
- [ ] **增强动态预览交互**（`ios/Sources/LivmoApp/Views/LivmoRootView.swift`、`android/app/src/main/java/com/livmo/app/ui/LivmoApp.kt`）
  - 预览卡片支持「静态封面图 + 长按/点击过渡播放」，并展示 HDR GainMap 保留状态。

---

## P2 — CLI、自动化测试与 CI/CD

- [ ] **`livmo-cli` 接入 `--compat` 外部转码后端**（`crates/livmo-cli/src/main.rs`、`crates/livmo-cli/src/transcode.rs`）
  - 探测系统工具（`ffmpeg` / `sips` / `heif-convert`）实现 `MediaTranscoder`，使 CLI 在 `-c/--compat` 下也能完成 HEIC → JPEG 与 LPCM → AAC 转码。
- [ ] **补充移动端自动化单元测试**
  - 为 `ios/` 增加 Swift 单元测试（队列配对、错误提示、格式匹配），并在 `.github/workflows/ios.yml` 中接入测试。
  - 为 `android/` 增加 `GalleryIndexCache`、`LivmoViewModel` 队列配对与状态机 JUnit 单元测试，并在 Android CI 中运行 `testReleaseUnitTest`。
- [ ] **持续跟进 CI OpenBSD 构建稳定性**（`.github/workflows/cli.yml`）
  - 观察 `openbsd-x86_64`（`vmactions/openbsd-vm@v1`）运行稳定性，如出现类似 FreeBSD VM 卡死情况则改用 `cross` / `rustc` 交叉编译。
- [ ] **Fragmented MP4 与音轨 `edts/elst` 偏移校准**（`crates/livmo-core/src/mov.rs`）
  - 改善带前导空编辑音频的 `still-image-time` 同步精度，并对 `moof`/`traf` 分段 MP4 提供更明确的探测/提示。
