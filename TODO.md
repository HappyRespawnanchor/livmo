# Livmo Todo List

本文档记录 **Livmo** 当前已识别的缺陷、体验优化点与后续迭代计划，按 **严重程度与投入产出比** 划分优先级。

---

## P0 — 稳定性与高频体验问题

- [x] **iOS iCloud 原图拉取进度与缓存修正**（`ios/Sources/LivmoApp/Media/PhotosGalleryService.swift`、`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift`）
  - 导出阶段绑定 `PHAssetResourceRequestOptions.progressHandler`，在转换进度栏提示「正在从 iCloud 下载…」。
  - 后台扫描预检（`isNetworkAccessAllowed = false`）遇到未下载到本地的云端图片时，避免永久缓存为 `still`，防止后续下载到本地后因 `modificationDate` 未变化而漏扫。
- [x] **Android 预览临时缓存归并清理**（`android/app/src/main/java/com/livmo/app/ui/LivmoApp.kt`、`android/app/src/main/java/com/livmo/app/viewmodel/LivmoViewModel.kt`）
  - 将 `resolvePreviewVideoUri` 生成的 `preview_v3_*.mp4` 统一移入 `workRoot`（`livmo_work/preview_cache/`），纳入「清理临时缓存」与 24 小时自动清理。
- [x] **双端批量失败一键重试**（`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift`、`android/app/src/main/java/com/livmo/app/viewmodel/LivmoViewModel.kt`）
  - 批量转换存在失败项时，在状态提示条增加 **「重试失败项」** 快捷按钮。
- [x] **核心引擎降低内存峰值**（`crates/livmo-core/src/convert.rs`、`crates/livmo-core/src/mov.rs`）
  - 优化 `inspect_path`、`extract_motion_video` 与转换过程中的大字节缓冲区复用，降低低内存设备（如 iPhone 7 Plus）批量处理高码率 4K 实况时的 OOM 风险。
- [x] **Android / CLI 兼容模式 HEIC → JPEG 可能双重旋转**（`android/.../media/AndroidMediaTranscoder.kt`、`crates/livmo-cli/src/transcode.rs`、`crates/livmo-core/src/convert.rs` `transcode_heic_still_to_jpeg`）
  - `ImageDecoder.decodeBitmap`（以及 ffmpeg ≥ 7.1 的 autorotate）会按 HEIC `irot`/EXIF 方向把像素转正，但 Rust 随后把原 HEIC EXIF（iPhone 竖拍通常 `Orientation=6`）原样注入，结果在相册里再转一次 → 竖拍照片横过来。
  - 修复：转码器输出已转正像素时，注入 EXIF 前把 `Orientation` 归一化为 1（iOS ImageIO 路径不转像素，不受影响）。**需用 iPhone 竖拍实况实机确认。**
- [x] **CLI 默认输出会与输入同名冲突 / `-y` 原地覆盖原图，且写出非原子**（`crates/livmo-cli/src/main.rs` `resolve_output_dir`、`crates/livmo-core/src/convert.rs` `build_and_write_live_pair` / 单文件写出）
  - 未指定 `-o` 时输出目录 = 输入目录，文件名 = `{stem}.jpg` / `{stem}.mov`：`PXL_001.jpg → PXL_001.jpg + .mov`、`MVIMG.jpg → MVIMG.jpg` 等默认直接报「文件已存在」；加 `-y` 则直接覆盖原图。
  - `fs::write` 直接写最终路径：中途崩溃/磁盘满会留下截断文件；Live 对先写图后写视频，视频失败时原 Motion Photo 已被覆盖、内嵌视频丢失。
  - 修复：同名冲突时自动加后缀（如 `_live` / `_motion`）或默认输出到子目录；写入改为同目录临时文件 + `rename`，Live 对两个文件都写成功后再落盘。
- [x] **Android 读取相册照片时 GPS 位置被系统抹掉**（`android/app/src/main/AndroidManifest.xml`、相册扫描 / 导入读取路径）
  - Android 10+ 通过 MediaStore 读取图片时，没有 `ACCESS_MEDIA_LOCATION` 权限并调用 `MediaStore.setRequireOriginal(uri)` 的话，EXIF 中的 GPS 会被系统抹掉；目前代码中两者都没有 → 转换出来的照片丢失拍摄地点。
  - 修复：声明并按需申请 `ACCESS_MEDIA_LOCATION`，读取前 `setRequireOriginal`；无权限时提示「位置信息将丢失」（系统照片选择器同样会去掉位置，可提示改用「选文件」）。

---

## P1 — 格式兼容与交互完善

- [x] **iOS 快捷指令补全 & 临时目录清理**（`ios/Sources/LivmoApp/Intents/LivmoAppIntents.swift`）
  - 为 `ConvertToMotionPhotoIntent` 增加目标格式参数（Google / 华为 / vivo）。
  - 执行完成后清理 `livmo_shortcut_*` 临时目录。
- [x] **Android MediaStore 保留原图拍摄时间**（`android/app/src/main/java/com/livmo/app/media/GalleryStorage.kt`）
  - 写入相册时补充 `MediaStore.MediaColumns.DATE_TAKEN` / `DATE_ADDED`，确保在各类国产系统相册中按原拍摄时间排序。
- [x] **Android 14+ HEIC → JPEG 保留 HDR GainMap**（`android/app/src/main/java/com/livmo/app/media/AndroidMediaTranscoder.kt`）
  - 在 Android 14+（API 34+）通过 `Bitmap.getGainmap()` 读取并编码 Ultra HDR GainMap JPEG（对齐 iOS 18 `kCGImageDestinationPreserveGainMap`）。
- [ ] **国产厂商格式多机型实测与扩展**（`crates/livmo-core/src/huawei.rs`、`crates/livmo-core/src/vivo.rs`）
  - 补充华为/荣耀（EMUI / HarmonyOS 4–6）、vivo/iQOO 多版本、OPPO/一加（`OpCamera`）实机样本验证，视需求补充 `OpCamera` 目标封装。
- [x] **转换后可选清理原图**（双端相册页）
  - 在自动存入相册后提供可选的「删除原图」系统确认流程（`PHPhotoLibrary.performChanges` / `MediaStore.createDeleteRequest`），减少重复照片堆积。
- [x] **增强动态预览交互**（`ios/Sources/LivmoApp/Views/LivmoRootView.swift`、`android/app/src/main/java/com/livmo/app/ui/LivmoApp.kt`）
  - 预览卡片支持「静态封面图 + 长按/点击过渡播放」，并展示 HDR GainMap 保留状态。
- [x] **iOS 18+ 分享扩展可能无法唤起主 App，且收件箱有残留/竞态**（`ios/ShareExtension/ShareViewController.swift`、`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift` `handleIncomingURL`）
  - `extensionContext.open` 在 Share Extension 中通常返回失败，回退的 responder 链 `perform("openURL:")` 在 iOS 18 起已失效 → 用户分享后 App 不打开，文件滞留在 App Group `SharedInbox/` 永不清理。
  - 主 App 在 `importFileURLs` 启动后固定 5 秒就删除批次目录，而复制是逐个串行进行的，大批量/大文件时后面的文件可能已被删掉。
  - 修复：改用 responder 链查找 `UIApplication` 调 `open(_:options:completionHandler:)`；导入完成后再删除批次目录；App 启动时清理过期的 `SharedInbox` 批次。**需 iOS 18 实机验证。**
- [x] **iOS 导入时在主线程同步读文件和解析**（`ios/Sources/LivmoApp/ViewModel/LivmoStore.swift` 约 515/542/572/664 行）
  - `LivmoStore` 是 `@MainActor`，`importFileURLs` 等处的 `copyItem` + `inspectFile`（Rust 侧会把整个文件读进内存）都跑在主线程，多选大体积实况时界面卡顿，严重时可能被系统看门狗杀掉。
  - 修复：把复制与 `inspectFile` 放进 `Task.detached`，只把结果切回主线程更新 UI。
- [ ] **Android 兼容模式全分辨率解码 HEIC 内存压力大**（`android/.../media/AndroidMediaTranscoder.kt` `heicToJpeg`）
  - 4800 万像素 HEIC 软件解码为 ARGB_8888 约 190 MB，再加 JPEG 输出缓冲与 Rust 侧视频字节，在 Android 10 低端机上容易 OOM（目前 `OutOfMemoryError` 会被捕获为失败项，不会闪退）。
  - 修复：批量时串行执行 HEIC 转码、编码后立即释放；必要时考虑 `ALLOCATOR_HARDWARE` 不可用时的降级提示。
- [ ] **待实机验证：从 iOS 系统相册「分享」实况照片时可能只拿到静态图**（`ios/ShareExtension/ShareViewController.swift`）
  - 目前只按 `UTType.image` / `UTType.movie` 判断；系统相册分享实况时附件可能只声明图片类型（或 live-photo bundle），导致视频部分没被复制、变成普通照片导入。

---

## P2 — CLI、自动化测试与 CI/CD

- [ ] **`livmo-cli` 无 `ffmpeg` 时的转码回退**（`crates/livmo-cli/src/transcode.rs`）
  - 当前 `--compat` 已通过 `FfmpegTranscoder` 调用系统 `ffmpeg` 完成 HEIC → JPEG 与 LPCM → AAC；后续可补充在未安装 `ffmpeg` 时自动回退 macOS `sips` / `heif-convert`，以及支持 HEIC → JPEG 保留 GainMap。
  - **待验证**：较老的 ffmpeg（7.1 之前，如 Ubuntu 24.04 自带的 6.1）不支持 HEIF 网格拼接，iPhone HEIC 可能只解出单个 512×512 分块或缩略图。应检测 ffmpeg 版本 / 校验输出尺寸，不满足时明确报错。
- [ ] **`mvhd.next_track_ID = 0xFFFFFFFF` 时整数溢出**（`crates/livmo-core/src/mov.rs:132-133`）
  - 变异模糊测试发现：`new_track_id + 1` 在 debug 构建下 panic，release 下回绕成 0，写出非法的 `next_track_ID`。按规范 `0xFFFFFFFF` 表示「需自行查找未用 ID」，应改为取现有 `tkhd.track_ID` 最大值 + 1，并用 `checked_add`。
- [ ] **补充移动端自动化单元测试**
  - 为 `ios/` 增加 Swift 单元测试（队列配对、错误提示、格式匹配），并在 `.github/workflows/ios.yml` 中接入测试。
  - 为 `android/` 增加 `GalleryIndexCache`、`LivmoViewModel` 队列配对与状态机 JUnit 单元测试，并在 Android CI 中运行 `testReleaseUnitTest`。
- [ ] **持续跟进 CI OpenBSD 构建稳定性**（`.github/workflows/cli.yml`）
  - 观察 `openbsd-x86_64`（`vmactions/openbsd-vm@v1`）运行稳定性，如出现类似 FreeBSD VM 卡死情况则改用 `cross` / `rustc` 交叉编译。
- [ ] **Fragmented MP4 与音轨 `edts/elst` 偏移校准**（`crates/livmo-core/src/mov.rs`）
  - 改善带前导空编辑音频的 `still-image-time` 同步精度，并对 `moof`/`traf` 分段 MP4 提供更明确的探测/提示。
- [ ] **评估是否支持 HEIC 直出 Motion Photo v2**（`crates/livmo-core/src/heic.rs`、`crates/livmo-core/src/convert.rs`）
  - 现状：`to-live` 已保留输入 HEIC，但单文件动态照片（`motion` / `huawei` / `vivo`）为跨品牌相册兼容统一输出 JPEG。
  - 虽然 Motion Photo v2 标准支持 HEIC（`meta` XMP item + 末尾 MP4），但多数国产相册（华为/vivo/旧版解析器）兼容性有限，定位较尴尬，暂缓决策。

---

## P3 — 远期规划（网页版 & 桌面 GUI，暂缓）

- [ ] **WebAssembly 网页版（`crates/livmo-wasm`）与 Tauri v2 桌面端**
  - 从 `crates/livmo-core/src/convert.rs` 抽离纯内存字节接口（`inspect_bytes` / `convert_*_bytes`），通过 `wasm-bindgen` 编译为纯浏览器本地运行（照片不上传服务器）。
  - 兼容模式按需懒加载 `libheif-js` / `ffmpeg.wasm`；网页端前端后续可直接复用到 Tauri v2 PC 客户端。
