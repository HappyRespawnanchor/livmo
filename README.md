<p align="center">
  <img src="assets/logo.svg" width="112" height="112" alt="livmo logo" />
</p>

<h1 align="center">livmo</h1>

<p align="center">
  Lossless bidirectional converter between <strong>Google Motion Photo</strong> (<code>.jpg</code>/<code>.heic</code>) and <strong>Apple Live Photo</strong> (paired <code>.jpg</code>/<code>.heic</code> + QuickTime <code>.mov</code>).
</p>

## Features (Phase 1)

- **Zero external runtime dependencies**: Pure-Rust container remuxing and metadata rewriting — no `ffmpeg` or `exiftool` required.
- **Google Motion Photo → Apple Live Photo (`to-live`)**:
  - Supports Motion Photo v1 (`GCamera:MotionPhoto` + `Container:Directory`) and legacy `MicroVideo` (`GCamera:MicroVideoOffset`).
  - Extracts the embedded MP4 and remuxes it losslessly into a QuickTime `.mov` (`ftyp qt  `) with `com.apple.quicktime.content.identifier` and a `mebx` `com.apple.quicktime.still-image-time` metadata track.
  - Injects Apple MakerNote Tag `17` (`0x0011`) with the matching UUID into the JPEG EXIF while preserving existing EXIF tags, and strips Motion Photo XMP tags.
- **Apple Live Photo → Google Motion Photo (`to-motion`)**:
  - Auto-discovers paired `.mov` / `.MOV` files by stem (or accepts `--video`).
  - Validates matching `AssetIdentifier` / `content.identifier` when present on both sides.
  - Remuxes the QuickTime `.mov` back into a clean MP4 (`ftyp isom`, stripping `meta` tracks) and writes a single-file JPEG with Motion Photo v1 XMP (`Container:Directory`).
- **Batch & Inspection**:
  - `livmo inspect` (human-readable or `--json`)
  - `livmo convert` (auto-detects Motion Photos and Live Photo pairs across files/directories in parallel with `rayon`).

## CLI Usage

```bash
# Auto-detect and batch-convert a directory in parallel (shorthand & explicit)
livmo ./photos -o ./converted -y
livmo convert ./photos -o ./converted -y

# Compatibility mode: transcode only HEIC -> JPG and LPCM -> AAC (video stream copied bit-exact)
livmo ./iphone_photos -o ./converted -c -y

# Inspect files or directories
livmo inspect photo.jpg pair.mov --json

# Convert Motion Photo -> Live Photo pair (.jpg/.heic + .mov)
livmo to-live IMG_001.jpg -o ./out

# Convert Live Photo pair -> Motion Photo (.jpg)
livmo to-motion IMG_002.jpg -o ./out
livmo to-motion IMG_002.HEIC -c -o ./out
livmo to-motion IMG_002.jpg --video IMG_002.MOV -o ./out
```

## Architecture

```text
livmo/
├── crates/
│   ├── livmo-core/   # Pure-Rust lossless parser, EXIF/MakerNote, XMP, ISOBMFF/QuickTime remuxer
│   └── livmo-cli/    # Multi-threaded CLI (clap + rayon + walkdir)
└── (Roadmap)
    ├── crates/livmo-ffi/   # UniFFI bindings
    ├── ios/                # SwiftUI (iOS 15+, Liquid Glass on iOS 26+) + PhotoKit
    └── android/            # Jetpack Compose (Material 3 Expressive, targetSdk 37) + MediaStore
```
