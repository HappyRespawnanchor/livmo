# AGENTS.md — Livmo Developer & Agent Guide

This file provides complete context so any developer or coding agent starting a fresh session can immediately understand the architecture, build commands, versioning rules, and UX invariants of **Livmo**.

## 1. Project Overview

**Livmo** is a lossless bidirectional converter between **Google/Android Motion Photos** (JPEG/HEIC with embedded XMP + trailing MP4) and **Apple Live Photos** (JPEG/HEIC + paired `.mov` with matching QuickTime `content.identifier`).

### Repository Structure
- `crates/livmo-core`: Pure Rust lossless remuxer & metadata engine (`thiserror` + `uuid` only; no C/system dependencies). Handles JPEG APP1/APP11/XMP, Container-1, GCamera, Samsung SEF, Huawei/Honor, vivo/iQOO (legacy dual-file & single-file), and QuickTime `moov`/`udta`/`meta`/`keys`/`ilst` atoms.
- `crates/livmo-cli`: Command-line binary `livmo` (`inspect`, `to-live`, `to-motion`).
- `crates/livmo-ffi`: UniFFI bridge exporting `inspect_file`, `convert_motion_to_live`, `convert_live_to_motion`, `core_version`, and callback trait `FfiTranscoder`.
- `android/`: Kotlin + Jetpack Compose Material 3 Expressive app (`com.livmo.app`).
- `ios/`: SwiftUI + iOS 26 Liquid Glass app (`com.livmo.app`) + `LivmoShareExtension` (`com.livmo.app.share`) + `AppIntents` shortcuts.
  - Supports **two iOS build definitions**:
    1. `ios/project.yml` (XcodeGen — used on macOS & GitHub Actions `xcode-27`, builds `Livmo` + `LivmoShareExtension`).
    2. `ios/Package.swift` + `ios/xtool.yml` (SwiftPM — used on Linux with `xtool` for cross-compiling `LivmoApp`).
- `scripts/`:
  - `scripts/build-android-rust.sh`: Builds `liblivmo_ffi.so` (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`) via Android NDK and regenerates Kotlin UniFFI bindings.
  - `scripts/build-ios-rust.sh`: Builds `aarch64-apple-ios` staticlib, `LivmoFFI.xcframework`, and regenerates Swift UniFFI bindings.
- `assets/`: Brand logo (`logo.svg`, `logo.png` — P1 Emerald Orbit Photo).

---

## 2. Independent Versioning & Release Policy

**Core engine** and **mobile shells** are versioned independently:

| Component | Version Source | Release Tag | Notes |
|---|---|---|---|
| **Rust Core & CLI** | `Cargo.toml` (`workspace.package.version`) | `core-v*` | Exposed to mobile shells at runtime via `coreVersion()` (`livmo-ffi`) |
| **Android Shell** | `android/app/build.gradle.kts` (`versionName` / `versionCode`) | `android-v*` | Read via `BuildConfig.VERSION_NAME` |
| **iOS Shell** | `ios/project.yml` (`MARKETING_VERSION` / `CURRENT_PROJECT_VERSION`) | `ios-v*` | `Info.plist` & `ShareExtension/Info.plist` reference `$(MARKETING_VERSION)` |
| **All Platforms** | — | `v*` | Triggers full release (`CLI` + `Android` + `iOS`) |

Both Android and iOS **Settings → About** display `Shell Version` alongside `Rust Core Version`.

---

## 3. Local Build, Test & Environment Commands

### Rust Core, CLI & FFI
```bash
cargo test --workspace --offline
```
- All 22 workspace tests (`livmo-core` 18, `livmo-cli` 3, `livmo-ffi` 1) should pass.
- **Never** hand-edit generated UniFFI bindings (`android/.../uniffi/livmo_ffi/livmo_ffi.kt`, `ios/Sources/LivmoFFI/livmo_ffi.swift`). Always edit `crates/livmo-ffi/src/lib.rs` and regenerate.

### Android (Linux Host)
- **Gradle binary** (when wrapper isn't used):
  `/home/Daniel/.gradle/wrapper/dists/gradle-9.5.0-bin/bvnork1r7n8i6kp5cnkibsc9q/gradle-9.5.0/bin/gradle`
- **Android NDK**: `/home/Daniel/Android/Sdk/ndk/28.2.13676358`
- **Rebuild Rust JNI & Kotlin UniFFI bindings** (also auto-triggered incrementally before `preBuild` via Gradle's `syncRustFfi` task when Rust sources change):
  ```bash
  CARGO_EXTRA_FLAGS=--offline ./scripts/build-android-rust.sh
  ```
- **Run Unit Tests & Build Release APK** (R8 minified + resource shrunk, ~5.0 MB, deterministic CI signing):
  ```bash
  gradle -p android testReleaseUnitTest assembleRelease
  # Output: android/app/build/outputs/apk/release/app-release.apk
  ```
- **Release Signing**:
  - `android/app/build.gradle.kts` checks `LIVMO_KEYSTORE_PATH` / `LIVMO_KEYSTORE_PASSWORD` / `LIVMO_KEY_ALIAS` / `LIVMO_KEY_PASSWORD` env vars (from GitHub Secrets `ANDROID_KEYSTORE_*`), and falls back to `debug` signing for local/PR builds when those env vars are absent. Never commit `.jks`/`.keystore` files or passwords into the repository.

### iOS (Linux `xtool` Cross-Build & macOS XcodeGen)
- **Rebuild iOS Rust staticlib / XCFramework / Swift bindings**:
  ```bash
  ./scripts/build-ios-rust.sh
  ```
- **Linux `xtool` (syntax check ONLY — DO NOT use or debug its IPA artifacts)**:
  - The user has explicitly abandoned `xtool`-packaged `.ipa` artifacts due to Linux cross-compilation/UI bugs. Do **not** spend time fixing `xtool` packaging/runtime issues.
  - Use `xtool dev build` only as an optional fast local Swift compile/type-check on Linux if desired:
    ```bash
    cd ios && LD_LIBRARY_PATH="/home/Daniel/.local/share/swiftly/lib" \
      PATH="/home/Daniel/.local/share/swiftly/bin:/home/Daniel/.local/bin:$PATH" \
      xtool dev build
    ```
- **Official iOS IPA builds (Source of Truth)**:
  - `.github/workflows/ios.yml` (`xcode-27` latest stable Xcode + `xcodegen generate` + `xcodebuild archive` unsigned IPA, including `Assets.xcassets`, `LivmoShareExtension`, and `AppIntents`).
  - **CRITICAL XcodeGen rule**: Never use `info: { path: ... }` blocks in `ios/project.yml` (XcodeGen overwrites the plist and wipes `UILaunchScreen`, `NSPhotoLibraryUsageDescription`, and `NSExtension`). Always keep `GENERATE_INFOPLIST_FILE: NO` + `INFOPLIST_FILE: ...` in `settings.base`.

---

## 4. Key Architectural & UX Invariants (Do Not Regress)

1. **Android Material 3 Theme (`Theme.kt`, `AppPreferences.kt`)**:
   - `dynamicColor` defaults to **`false`** so Livmo uses its emerald brand palette out of the box.
   - `ExpressiveLightColors` and `ExpressiveDarkColors` **must** explicitly define `surfaceContainerLowest..Highest`, `surfaceDim`, `surfaceBright`, `outline`, `outlineVariant` — omitting them causes M3 `1.4.0` to fall back to pinkish/purple surface tints.
2. **Android Adaptive Layout (`LivmoApp.kt`, `GalleryTab.kt`, `ImportTab.kt`, `ConversionDock.kt`, `InspectorPane.kt`, `SettingsScreen.kt`)**:
   - Three distinct modes:
     - **Phone Portrait**: Bottom `NavigationBar` + single pane + `ModalBottomSheet` inspector. Add `12.dp` bottom padding when no action button is shown so rounded cards never touch the `NavigationBar`.
     - **Phone Landscape** (`maxWidth >= 600.dp && maxHeight < 480.dp`): Left `NavigationRail` + `48.dp` single-line `TopAppBar` + `232.dp` left control column + full-height right content area + `displayCutout` insets (no permanent right inspector pane).
     - **Tablet** (`minOf(maxWidth, maxHeight) >= 600.dp`): Left `NavigationRail` + permanent split-pane `InspectorDetailPane`.
   - Predictive back is enabled (`android:enableOnBackInvokedCallback="true"` in `AndroidManifest.xml`).
3. **iOS Visuals & Liquid Glass (`LivmoRootView.swift`, `InspectorView.swift`, `AccentColor.colorset`)**:
   - Dark mode `AccentColor` is `#0D9468` (deep emerald) so white text on `.glassProminent` / `.borderedProminent` buttons stays high-contrast (bright mint `#67E0B0` washes out white text).
   - Top-left brand badge uses `.sharedBackgroundVisibility(.hidden)` on iOS 26+ (`#if compiler(>=6.2)`) so it is not rendered inside a fake glass button pill.
   - Guard iOS 26 APIs (`GlassEffectContainer`, `.glassEffect`, `.glass`, `.glassProminent`, `.sharedBackgroundVisibility`) with `#if compiler(>=6.2)` + `if #available(iOS 26.0, *)` so older toolchains/SwiftPM can still build cleanly.
4. **Gallery Scanning, Pull-to-Refresh & Selection**:
   - **Never** insert/remove an external linear progress banner above `ScrollView` during pull-to-refresh (`isRefreshingGallery`); let `.refreshable` / `PullToRefreshBox` handle refresh UI so the scroll view never jitters.
   - **Permissions**:
     - Android: Always allow re-tapping the main "Allow & Scan Gallery" button; show "Open App Settings" only as a secondary button after denial, and sync in `MainActivity.onResume()`.
     - iOS: `.denied`/`.restricted` cannot re-prompt in-app — open `UIApplication.openSettingsURLString` and auto-refresh on `scenePhase == .active`.
   - **Limited Access** (`PHAuthorizationStatus.limited` / `READ_MEDIA_VISUAL_USER_SELECTED`): Display an independent "Limited photo access + Add Photos" banner above the filter chips (plus inside empty states), never cramped inside the filter chip row. Keep `PHPhotoLibraryPreventAutomaticLimitedAccessAlert = true` in `ios/Info.plist` so iOS does not nag users with automatic limited-access prompts on launch.
   - **Batch Selection & Tips**: Both Android and iOS Galleries support per-filter **Select All / Deselect All**, **long-press drag-to-select**, and show a clear user note explaining that seeing converted/unconverted files as still images in the opposite OS's stock gallery is normal.
5. **Share Sheet & iOS Shortcuts**:
   - Android: `MainActivity` (`launchMode="singleTask"`) handles `ACTION_SEND` / `ACTION_SEND_MULTIPLE`.
   - iOS: `LivmoShareExtension` (`group.com.livmo.app` -> `livmo://import?batch=`, including `PHLivePhoto` attachment fallback) + `CFBundleDocumentTypes` + `onOpenURL` in `LivmoAppMain.swift`; `LivmoAppIntents.swift` exposes localized (`en`/`zh-Hans`) `ConvertToLivePhotoIntent` and `ConvertToMotionPhotoIntent`.
