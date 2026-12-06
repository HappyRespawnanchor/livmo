<p align="center">
  <img src="assets/logo.svg" width="112" height="112" alt="livmo logo" />
</p>

<h1 align="center">livmo</h1>

<p align="center">
  <strong>Google 动态照片（Motion Photo）</strong>（<code>.jpg</code>/<code>.heic</code>）与 <strong>Apple 实况照片（Live Photo）</strong>（配对 <code>.jpg</code>/<code>.heic</code> + QuickTime <code>.mov</code>）之间的无损双向转换工具。
</p>

<p align="center">
  <a href="README.md">English</a> | <a href="README.zh-CN.md"><strong>简体中文</strong></a>
</p>

<p align="center">
  <a href="https://github.com/HappyRespawnanchor/livmo/actions/workflows/cli.yml"><img src="https://github.com/HappyRespawnanchor/livmo/actions/workflows/cli.yml/badge.svg" alt="CLI Build" /></a>
  <a href="https://github.com/HappyRespawnanchor/livmo/actions/workflows/android.yml"><img src="https://github.com/HappyRespawnanchor/livmo/actions/workflows/android.yml/badge.svg" alt="Android Build" /></a>
  <a href="https://github.com/HappyRespawnanchor/livmo/actions/workflows/ios.yml"><img src="https://github.com/HappyRespawnanchor/livmo/actions/workflows/ios.yml/badge.svg" alt="iOS Build" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-087F5B.svg" alt="MIT License" /></a>
</p>

---

## 核心特性

- **纯 Rust 无损封装引擎（`livmo-core`）**：直接字节级重封装 MP4 ↔ QuickTime `.mov`（`ftyp qt  ` ↔ `ftyp isom`）、保留原 EXIF/GPS 与注入 Apple MakerNote Tag `17`（`0x0011`）、兼容 Motion Photo v1（`GCamera:MotionPhoto` + `Container:Directory`）、旧版 `MicroVideo`（`GCamera:MicroVideoOffset`）、三星 SEF、华为/荣耀以及 vivo/iQOO（新版单文件与旧版 `.jpg` + `.mp4` 双文件）动态照片——**无损模式下零外部运行时依赖**。
- **选择性兼容模式（`-c` / 原生硬件转码）**：**视频流（`H.264` / `HEVC`）始终位精确直拷、绝不重编码画质**；仅当检测到安卓无法播放的 `HEIC` 静照或苹果 `LPCM` 音轨时，才按需调用平台原生编解码器转成 `JPEG`（归一化 EXIF 方向，Android 14+ / iOS 18+ 保留 HDR GainMap）与 `AAC`（CLI 调用 `ffmpeg` / `sips` / `heif-convert`，Android 调用 `ImageDecoder` + `MediaCodec`/`MediaMuxer`，iOS 调用 `ImageIO` + `AVAssetReader`/`AVAssetWriter`）。
- **全平台一套核**：同一个 Rust 核心驱动 **命令行 CLI**（Linux / macOS / Windows）、**Android App**（Jetpack Compose Material 3 Expressive）与 **iOS / iPadOS App**（SwiftUI + iOS 26 液态玻璃 Liquid Glass）。

---

## 各端版本对比

| 版本 | 技术栈 | 系统要求 | 核心能力 |
| :--- | :--- | :--- | :--- |
| **CLI (`livmo`)** | Rust (`clap` + `rayon` + `walkdir`) | Linux / macOS / Windows | 目录多线程并发批处理、`inspect --json` 元数据检查、`livmo ./目录` 简写、POSIX 语言环境变量自动中英文、可选 `-c` 借助 `ffmpeg` 兼容转换 |
| **Android (`com.livmo.app`)** | Kotlin + Jetpack Compose MD3E + UniFFI | Android 10+（`minSdk 29`，`targetSdk 37`） | 零权限系统照片选择器、文件/拖拽/系统分享导入、按需授权后的增量相册扫描（下拉刷新 + 横滑连选 + `ACCESS_MEDIA_LOCATION` GPS 保留 + Android 14+ 部分授权）、内置动态预览播放器、智能机型目标规则、导出至 `Pictures/Livmo` 与 `Movies/Livmo`、应用内实时语言与主题切换、开源许可声明 |
| **iOS / iPadOS (`com.livmo.app`)** | SwiftUI + PhotoKit + UniFFI (`Swift 5.9+`) | iOS 15+（iOS 26+ 开启原生液态玻璃） | `PhotosPicker`、「文件」、拖拽导入、`LivmoShareExtension`（含 `PHLivePhoto` 提取回退）与 `AppIntents` 快捷指令、按需相册增量扫描（实况图零 IO 快路径 + 安卓动态图/旧版 vivo 双文件识别）、内置动态预览播放器、`PHAssetCreationRequest` 写入系统**真·实况照片**、原生分享、实时语言与主题切换、提供无签名 `.ipa` 适配 LiveContainer / AltStore |

---

## 总体架构

```mermaid
flowchart TB
    subgraph Rust["Rust 核心工作区"]
        CORE["livmo-core<br/>纯 Rust 容器解析与无损封装核心<br/>(JPEG / HEIC / EXIF / XMP / ISOBMFF / QuickTime)"]
        CLI["livmo-cli<br/>命令行工具 + rayon 多核并发<br/>可选 FfmpegTranscoder (-c)"]
        FFI["livmo-ffi<br/>UniFFI 0.29 跨语言绑定<br/>FfiTranscoder 平台转码回调接口"]
        CLI --> CORE
        FFI --> CORE
    end

    subgraph Mobile["原生移动端"]
        AND["Android (Jetpack Compose MD3E)<br/>AndroidMediaTranscoder<br/>(ImageDecoder + MediaCodec)<br/>Photo Picker / MediaStore 增量扫描"]
        IOS["iOS / iPadOS (SwiftUI + iOS 26 Liquid Glass)<br/>AppleMediaTranscoder<br/>(ImageIO + AVFoundation)<br/>PhotosPicker / PhotoKit 实况照片写入"]
        AND -->|"JNI (.so) + Kotlin"| FFI
        IOS -->|"XCFramework (.a) + Swift"| FFI
    end
```

### 仓库目录结构

```text
livmo/
├── .github/workflows/
│   ├── cli.yml               # 自动测试、clippy 与构建 Linux/macOS/Windows CLI 产物
│   ├── android.yml           # 自动交叉编译 Android Rust JNI 库、运行单元测试并构建 Release APK
│   ├── ios.yml               # 基于 xcode-27 自动构建 XCFramework、运行 LivmoAppTests 并产出无签名 IPA
│   └── release.yml           # 推送 v* 标签时自动发布三端产物到 GitHub Releases
├── assets/
│   ├── logo.svg              # 定稿 P1 翡翠环箭相框矢量 Logo
│   └── logo.png              # 512x512 位图 Logo
├── crates/
│   ├── livmo-core/           # 解析、EXIF/MakerNote、XMP、ISOBMFF/QuickTime 无损互转核心
│   ├── livmo-cli/            # 命令行程序、多语言与 ffmpeg 选择性转码适配
│   └── livmo-ffi/            # UniFFI 接口导出与 Kotlin/Swift 绑定生成工具
├── android/                  # Android Gradle / Jetpack Compose MD3E 工程
├── ios/                      # SwiftPM / xtool.yml / XcodeGen (project.yml) SwiftUI 工程
└── scripts/
    ├── build-android-rust.sh # 交叉编译全 4 架构 liblivmo_ffi.so 与 Kotlin 绑定（Gradle syncRustFfi 自动增量同步）
    └── build-ios-rust.sh     # 交叉编译真机/模拟器 liblivmo_ffi.a、LivmoFFI.xcframework 与 Swift 绑定
```

### 转换原理细节

1. **格式探测（`inspect_path`）**：
   - 自动识别 Google **Motion Photo v1**、旧版 **MicroVideo**、**三星 SEF**、苹果实况图静态照片（MakerNote `0x0011` UUID / XMP）以及 QuickTime `.mov`（`com.apple.quicktime.content.identifier` 与 `still-image-time` 元数据轨）。
2. **安卓动态照 → 苹果实况照（`to-live`）**：
   - 切出图片尾部内嵌 MP4，无损重封装为带 `content.identifier` 和 `mebx` `still-image-time` 轨道的 QuickTime `.mov`。
   - 将配对 UUID 写入图像 EXIF Apple MakerNote Tag `17`（完整保留原相机参数与 GPS 信息），并清理谷歌 Motion Photo XMP 标签。
3. **苹果实况照 → 安卓动态照（`to-motion`）**：
   - 自动按 `AssetIdentifier` 或同目录同名匹配 `.mov`，校验双端标识一致。
   - 把 `.mov` 重封装回纯净 MP4（兼容模式下仅对 HEIC/LPCM 做选择性转码，视频流直拷），追加到照片尾部并写入 Motion Photo v1 XMP 索引与封面时间戳。

---

## CLI 用法示例

```bash
# 自动识别文件或目录并多线程批量互转（支持省略 convert 子命令）
livmo ./photos -o ./converted -y
livmo convert ./photos -o ./converted -y

# 开启兼容模式：仅当遇到 HEIC 或 LPCM 音轨时转码，确保安卓相册可正常播放
livmo ./iphone_photos -o ./converted -c -y

# 检测文件或目录元数据（支持 --json 输出）
livmo inspect photo.jpg pair.mov --json

# 指定转换方向：动态照片 -> 实况照片（生成配对照片 + .mov）
livmo to-live PXL_001.jpg -o ./out

# 指定转换方向：实况照片对 -> 动态照片（单文件 .jpg）
livmo to-motion IMG_002.jpg -o ./out
livmo to-motion IMG_002.HEIC -c -o ./out
livmo to-motion IMG_002.jpg --video IMG_002.MOV -o ./out
```

常用参数：`-o/--output <目录>`、`-y/--overwrite`、`-c/--compat`、`-q/--quiet`、`--json`、`-v/--version`。

---

## 本地构建方法

### 1. 构建 CLI

```bash
# 前置依赖：Rust 工具链（1.85+ / Edition 2024）
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p livmo-cli
# 产物路径：target/release/livmo
```

*(仅 CLI 开启 `-c` 兼容模式时需要环境中有 `ffmpeg`；纯无损模式不依赖任何外部命令。)*

### 2. 构建 Android APK

**前置依赖**：
- Rust Android 编译目标：
  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  ```
- Android SDK（API 36 + NDK）、JDK 17 与 Gradle 9.5+

**构建命令**：
```bash
# 1. 交叉编译 Rust JNI 动态库（全 4 架构）并刷新 Kotlin UniFFI 绑定
#    （Gradle preBuild 前也会通过 syncRustFfi 自动增量检查同步）
chmod +x scripts/build-android-rust.sh
./scripts/build-android-rust.sh

# 2. 运行单元测试并编译 Release APK（或 assembleDebug）
gradle -p android testReleaseUnitTest assembleRelease
# 产物路径：android/app/build/outputs/apk/release/app-release.apk
```

### 3. 构建 iOS IPA（macOS / GitHub Actions / `xtool`）

**方式 A — macOS（`Xcode 26` + `XcodeGen`，与云端工作流一致）**：
```bash
rustup target add aarch64-apple-ios
brew install xcodegen

# 1. 编译 arm64 iOS 静态库并打包 LivmoFFI.xcframework
chmod +x scripts/build-ios-rust.sh
./scripts/build-ios-rust.sh

# 2. 生成 Xcode 工程并打出无签名 IPA（可直接导入 LiveContainer / AltStore / SideStore）
cd ios
xcodegen generate
xcodebuild -project Livmo.xcodeproj -scheme Livmo -configuration Release -sdk iphoneos \
  -archivePath build/Livmo.xcarchive archive \
  CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""

mkdir -p build/ipa/Payload
cp -R build/Livmo.xcarchive/Products/Applications/*.app build/ipa/Payload/
(cd build/ipa && zip -r ../Livmo-ios-unsigned.ipa Payload)
```

**方式 B — Linux 下通过 `xtool` 进行 Swift 编译与可用性检查（仅语法检查，正式 `.ipa` 请使用方式 A / CI）**：
```bash
./scripts/build-ios-rust.sh
cd ios && xtool dev build
```

---

## GitHub Actions 自动构建与发布

- 每次推送到 `main` 分支都会自动并行触发三套 CI：
  - [`CLI Build`](.github/workflows/cli.yml)：运行单元测试与 `clippy`，并产出 **Linux（`x86_64`、`aarch64`、`armv7`、`i686`、`riscv64`、`ppc64le`、`s390x`、`loongarch64` 龙芯 — gnu/musl）**、**macOS（`aarch64`、`x86_64`）**、**Windows（`x86_64`、`aarch64`、`i686`）**、**FreeBSD** 及 **OpenBSD** 二进制包。
  - [`Android Build`](.github/workflows/android.yml)：自动构建全 4 架构 Rust Android 动态库（`arm64-v8a`、`armeabi-v7a`、`x86_64`、`x86`）与 `Livmo-android-release-apk`。
  - [`iOS Build`](.github/workflows/ios.yml)：在 **`xcode-27`**（最新正式版 Xcode / iOS SDK，启用原生**液态玻璃 Liquid Glass**）环境下打包上传 **`Livmo-ios-unsigned-ipa`**。
- 推送版本标签（如 `git tag v0.1.0 && git push origin v0.1.0`）时，[`Release`](.github/workflows/release.yml) 会把三端成品统一发布到 **GitHub Releases** 页面。

---

## 开发文档

如需了解完整的多端架构关系网、逐文件模块职责、UniFFI 契约、本地构建命令及发版红线，请参阅 [**完整开发与架构接手指南（`DEVELOPMENT.md`）**](DEVELOPMENT.md)。

---

## 独立版本体系与发版规范

Livmo 将 **Rust 核心引擎** 与 **Android / iOS 客户端壳** 的版本号解耦管理，支持只更新壳或只更新核心库：

| 组件 | 版本定义位置 | 独立发版 Tag |
|---|---|---|
| **Rust 核心库 & CLI** | `Cargo.toml`（`workspace.package.version`） | `core-v*`（仅发布 CLI） |
| **Android 客户端壳** | `android/app/build.gradle.kts`（`versionName` / `versionCode`） | `android-v*`（仅发布 Android APK） |
| **iOS 客户端壳** | `ios/project.yml`（`MARKETING_VERSION` / `CURRENT_PROJECT_VERSION`） | `ios-v*`（仅发布 iOS IPA） |
| **全平台联合发版** | — | `v*`（CLI + Android + iOS） |

Android 与 iOS 客户端的 **设置 → 关于** 页面会分别动态读取并显示各自的壳版本以及内嵌 Rust 核心库的实际版本号（通过 UniFFI `coreVersion()` 获取）。

本项目基于 [MIT License](LICENSE) 开源发布。
