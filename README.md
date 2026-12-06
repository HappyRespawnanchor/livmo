<p align="center">
  <img src="assets/logo.svg" width="112" height="112" alt="livmo logo" />
</p>

<h1 align="center">livmo</h1>

<p align="center">
  Lossless bidirectional converter between <strong>Google Motion Photo</strong> (<code>.jpg</code>/<code>.heic</code>) and <strong>Apple Live Photo</strong> (paired <code>.jpg</code>/<code>.heic</code> + QuickTime <code>.mov</code>).
</p>

<p align="center">
  <a href="README.md"><strong>English</strong></a> | <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/HappyRespawnanchor/livmo/actions/workflows/cli.yml"><img src="https://github.com/HappyRespawnanchor/livmo/actions/workflows/cli.yml/badge.svg" alt="CLI Build" /></a>
  <a href="https://github.com/HappyRespawnanchor/livmo/actions/workflows/android.yml"><img src="https://github.com/HappyRespawnanchor/livmo/actions/workflows/android.yml/badge.svg" alt="Android Build" /></a>
  <a href="https://github.com/HappyRespawnanchor/livmo/actions/workflows/ios.yml"><img src="https://github.com/HappyRespawnanchor/livmo/actions/workflows/ios.yml/badge.svg" alt="iOS Build" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-087F5B.svg" alt="MIT License" /></a>
</p>

---

## Highlights

- **Pure-Rust Lossless Remuxer (`livmo-core`)**: Bit-exact MP4 ↔ QuickTime `.mov` (`ftyp qt  ` ↔ `ftyp isom`) remuxing, EXIF/GPS/MakerNote Tag `17` (`0x0011`) preservation & injection, Motion Photo v1 (`GCamera:MotionPhoto` + `Container:Directory`), legacy `MicroVideo` (`GCamera:MicroVideoOffset`), Samsung SEF trailer, Huawei/Honor, and vivo/iQOO (single-file & legacy `.jpg` + `.mp4` pair) support — **zero external dependencies** in lossless mode.
- **Selective Compatibility Mode (`-c` / Native Platform Codecs)**: Video streams (`H.264` / `HEVC`) are **always copied bit-exact without re-encoding**. Only incompatible still-image formats (`HEIC` → `JPEG`, normalizing EXIF orientation and preserving HDR GainMap on Android 14+ / iOS 18+) or incompatible audio tracks (`LPCM` → `AAC`) are selectively adapted via `ffmpeg` / `sips` / `heif-convert` (CLI), `ImageDecoder` + `MediaCodec`/`MediaMuxer` (Android), or `ImageIO` + `AVAssetReader`/`AVAssetWriter` (iOS).
- **Cross-Platform Delivery**: Single Rust core shared across **CLI** (Linux / macOS / Windows), **Android** (Jetpack Compose Material 3 Expressive), and **iOS / iPadOS** (SwiftUI + iOS 26 Liquid Glass).

---

## Platform Editions

| Platform | Tech Stack | Minimum OS / Target | Key Capabilities |
| :--- | :--- | :--- | :--- |
| **CLI (`livmo`)** | Rust (`clap` + `rayon` + `walkdir`) | Linux / macOS / Windows | Parallel batch directory conversion, `inspect --json`, shorthand `livmo ./dir`, POSIX locale auto-i18n (`zh`/`en`), optional `-c` via `ffmpeg` |
| **Android (`com.livmo.app`)** | Kotlin + Jetpack Compose MD3E + UniFFI | Android 10+ (`minSdk 29`, `targetSdk 37`) | Zero-permission Photo Picker, Files, Drag & Drop & System Share import, on-demand incremental MediaStore scanner (pull-to-refresh, swipe-to-select, `ACCESS_MEDIA_LOCATION` GPS preservation), in-app dynamic preview player, smart vendor-aware target rules, MediaStore export to `Pictures/Livmo` & `Movies/Livmo`, live language (`System`/`zh`/`en`) & Material theme switching |
| **iOS / iPadOS (`com.livmo.app`)** | SwiftUI + PhotoKit + UniFFI (`Swift 5.9+`) | iOS 15+ (Liquid Glass on iOS 26+) | `PhotosPicker`, Files, Drag & Drop, `LivmoShareExtension` (with `PHLivePhoto` fallback) & `AppIntents` Shortcuts, incremental `PHAsset` scanner (`photoLive` zero-I/O fast path + Motion Photo / legacy vivo inspection), in-app dynamic preview player, native Live Photo saving via `PHAssetCreationRequest`, `ShareLink`, live language & theme switching, unsigned `.ipa` for LiveContainer / AltStore |

---

## Architecture

```mermaid
flowchart TB
    subgraph Rust["Rust Workspace"]
        CORE["livmo-core<br/>Pure-Rust Parser & Lossless Remuxer<br/>(JPEG / HEIC / EXIF / XMP / ISOBMFF / QuickTime)"]
        CLI["livmo-cli<br/>CLI Binary + rayon Parallelism<br/>Optional FfmpegTranscoder (-c)"]
        FFI["livmo-ffi<br/>UniFFI 0.29 Bindings<br/>FfiTranscoder Callback Trait"]
        CLI --> CORE
        FFI --> CORE
    end

    subgraph Mobile["Native Mobile Apps"]
        AND["Android (Jetpack Compose MD3E)<br/>AndroidMediaTranscoder<br/>(ImageDecoder + MediaCodec)<br/>Photo Picker / MediaStore Scanner"]
        IOS["iOS / iPadOS (SwiftUI + iOS 26 Liquid Glass)<br/>AppleMediaTranscoder<br/>(ImageIO + AVFoundation)<br/>PhotosPicker / PhotoKit Live Photo Writer"]
        AND -->|"JNI (.so) + Kotlin"| FFI
        IOS -->|"XCFramework (.a) + Swift"| FFI
    end
```

### Repository Layout

```text
livmo/
├── .github/workflows/
│   ├── cli.yml              # CI: Rust test + clippy + Linux/macOS/Windows CLI binaries
│   ├── android.yml          # CI: Rust Android JNI libs + unit tests + Gradle Release APK
│   ├── ios.yml              # CI: xcode-27 Rust XCFramework + XcodeGen + LivmoAppTests + unsigned iOS IPA
│   └── release.yml          # Tag v* Release: publishes CLI, Android APK & iOS IPA
├── assets/
│   ├── logo.svg             # Official P1 logo vector
│   └── logo.png             # 512x512 rendered logo
├── crates/
│   ├── livmo-core/          # Core remuxer, EXIF/MakerNote, XMP, HEIC/ISO-BMFF, Motion/Live logic
│   ├── livmo-cli/           # CLI entry point, i18n, selective ffmpeg compatibility adapter
│   └── livmo-ffi/           # UniFFI scaffolding & Kotlin/Swift bindgen binary
├── android/                 # Android Studio / Gradle project (Kotlin, Compose MD3E)
├── ios/                     # SwiftPM / xtool.yml / XcodeGen (project.yml) SwiftUI app
└── scripts/
    ├── build-android-rust.sh # Cross-compile 4-ABI liblivmo_ffi.so + Kotlin bindings (auto-synced by Gradle syncRustFfi)
    └── build-ios-rust.sh     # Cross-compile arm64/sim liblivmo_ffi.a + LivmoFFI.xcframework + Swift bindings
```

### Core Conversion Pipeline (`livmo-core`)

1. **Inspection (`inspect_path`)**:
   - Detects **Google Motion Photo v1** (`GCamera:MotionPhoto` + `Container:Directory`), **legacy MicroVideo** (`GCamera:MicroVideoOffset`), **Samsung SEF Motion Photo** (`MotionPhoto_Data`), **Apple Live Photo images** (Apple MakerNote tag `0x0011` UUID / XMP), and paired **QuickTime `.mov`** files (`com.apple.quicktime.content.identifier` + `still-image-time`).
2. **Motion Photo → Live Photo (`motion_to_live_with_transcoder`)**:
   - Extracts the appended MP4 container, remuxes it into a QuickTime `.mov` (`ftyp qt  `) with `com.apple.quicktime.content.identifier` and a synchronized `mebx` `com.apple.quicktime.still-image-time` metadata track.
   - Injects the matching UUID into EXIF Apple MakerNote tag `17` (`0x0011`) while preserving all original EXIF/GPS/camera tags and stripping Motion Photo XMP tags.
3. **Live Photo → Motion Photo (`live_to_motion_with_transcoder`)**:
   - Discovers matching `.mov` by asset UUID or filename stem.
   - Remuxes QuickTime `.mov` into a clean MP4 (`ftyp isom`, stripping Apple metadata tracks) and optionally invokes platform `MediaTranscoder` in `Compat` mode for HEIC → JPEG / LPCM → AAC.
   - Appends the MP4 stream and writes Motion Photo v1 XMP (`Container:Directory` + `GCamera:MotionPhotoPresentationTimestampUs`).

---

## CLI Usage

```bash
# Auto-detect and batch-convert files or directories in parallel (shorthand or explicit)
livmo ./photos -o ./converted -y
livmo convert ./photos -o ./converted -y

# Compatibility mode: transcode HEIC -> JPEG and LPCM -> AAC when needed (video stream copied bit-exact)
livmo ./iphone_photos -o ./converted -c -y

# Inspect files or directories (supports machine-readable JSON)
livmo inspect photo.jpg pair.mov --json

# Explicitly convert Motion Photo -> Apple Live Photo pair (.jpg/.heic + .mov)
livmo to-live PXL_001.jpg -o ./out

# Explicitly convert Apple Live Photo pair -> Google Motion Photo (.jpg)
livmo to-motion IMG_002.jpg -o ./out
livmo to-motion IMG_002.HEIC -c -o ./out
livmo to-motion IMG_002.jpg --video IMG_002.MOV -o ./out
```

Useful flags: `-o/--output <DIR>`, `-y/--overwrite`, `-c/--compat`, `-q/--quiet`, `--json`, `-v/--version`.

---

## Build Instructions

### 1. CLI (Rust)

```bash
# Prerequisites: Rust toolchain (1.85+ / Edition 2024)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p livmo-cli
# Binary output: target/release/livmo
```

*(Optional `-c` compatibility mode on CLI uses `ffmpeg` in `PATH`; lossless mode requires zero external binaries.)*

### 2. Android APK

**Prerequisites:**
- Rust toolchain with Android targets:
  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  ```
- Android SDK (API 36 platform + NDK) & JDK 17 + Gradle 9.5+

**Build steps:**
```bash
# 1. Cross-compile Rust JNI libraries (.so) & regenerate UniFFI Kotlin bindings
#    (Also auto-triggered incrementally before preBuild by Gradle's syncRustFfi task)
chmod +x scripts/build-android-rust.sh
./scripts/build-android-rust.sh

# 2. Run unit tests & build Release APK (or assembleDebug)
gradle -p android testReleaseUnitTest assembleRelease
# Output: android/app/build/outputs/apk/release/app-release.apk
```

### 3. iOS IPA (`macos` / GitHub Actions / `xtool`)

**Option A — macOS (`Xcode 26` + `XcodeGen`, also used by `.github/workflows/ios.yml`):**
```bash
rustup target add aarch64-apple-ios
brew install xcodegen

# 1. Build arm64 static library & LivmoFFI.xcframework + Swift bindings
chmod +x scripts/build-ios-rust.sh
./scripts/build-ios-rust.sh

# 2. Generate Livmo.xcodeproj & archive unsigned .ipa (for LiveContainer / AltStore / SideStore)
cd ios
xcodegen generate
xcodebuild -project Livmo.xcodeproj -scheme Livmo -configuration Release -sdk iphoneos \
  -archivePath build/Livmo.xcarchive archive \
  CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""

mkdir -p build/ipa/Payload
cp -R build/Livmo.xcarchive/Products/Applications/*.app build/ipa/Payload/
(cd build/ipa && zip -r ../Livmo-ios-unsigned.ipa Payload)
```

**Option B — Linux Swift compile & availability check via `xtool` (type-check only; official `.ipa` is built via Option A / CI):**
```bash
./scripts/build-ios-rust.sh
cd ios && xtool dev build
```

---

## GitHub Actions & Releases

- Every push to `main` automatically runs:
  - [`CLI Build`](.github/workflows/cli.yml) — tests, `clippy`, and binaries for **Linux (`x86_64`, `aarch64`, `armv7`, `i686`, `riscv64`, `ppc64le`, `s390x`, `loongarch64` — gnu/musl)**, **macOS (`aarch64`, `x86_64`)**, **Windows (`x86_64`, `aarch64`, `i686`)**, **FreeBSD**, and **OpenBSD**.
  - [`Android Build`](.github/workflows/android.yml) — builds `liblivmo_ffi.so` (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`) + `Livmo-android-release-apk`.
  - [`iOS Build`](.github/workflows/ios.yml) — runs on **`xcode-27`** (latest stable Xcode / iOS SDK with native **Liquid Glass**) and uploads **`Livmo-ios-unsigned-ipa`** for LiveContainer / AltStore / SideStore.
- Pushing a version tag (e.g. `git tag v0.1.0 && git push origin v0.1.0`) triggers [`Release`](.github/workflows/release.yml) to publish all 3 platform artifacts under **GitHub Releases**.

---

## Documentation

For full architecture diagrams, file-by-file module maps, FFI contracts, local build instructions, and release workflows, see the [**Developer Handover Guide (`DEVELOPMENT.md`)**](DEVELOPMENT.md).

---

## Versioning & Independent Releases

Livmo versions the **Rust core engine** and each **mobile shell** independently so UI shells or the core remuxer can evolve on their own cadence:

| Component | Version Source | Release Tag Pattern |
|---|---|---|
| **Rust Core & CLI** | `Cargo.toml` (`workspace.package.version`) | `core-v*` (CLI binaries only) |
| **Android Shell** | `android/app/build.gradle.kts` (`versionName` / `versionCode`) | `android-v*` (Android APK only) |
| **iOS Shell** | `ios/project.yml` (`MARKETING_VERSION` / `CURRENT_PROJECT_VERSION`) | `ios-v*` (iOS IPA only) |
| **All Platforms** | — | `v*` (CLI + Android + iOS) |

Both mobile apps dynamically display **their own shell version alongside the embedded Rust core version** (via `coreVersion()` over UniFFI) in **Settings → About**.

Released under the [MIT License](LICENSE).
