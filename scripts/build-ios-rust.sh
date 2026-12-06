#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IOS_DIR="$ROOT/ios"
FRAMEWORKS_DIR="$IOS_DIR/Frameworks"
HEADERS_DIR="$FRAMEWORKS_DIR/headers"
XCFRAMEWORK_OUT="$FRAMEWORKS_DIR/LivmoFFI.xcframework"
BINDINGS_TMP="$ROOT/target/ios_bindings_tmp"

if [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

BUILD_SIM="${BUILD_IOS_SIM:-0}"
EXTRA_FLAGS="${CARGO_EXTRA_FLAGS:-}"
for arg in "$@"; do
  case "$arg" in
    --sim) BUILD_SIM=1 ;;
  esac
done

mkdir -p "$FRAMEWORKS_DIR" "$HEADERS_DIR" "$IOS_DIR/Sources/LivmoFFI"

echo "Building livmo-ffi staticlib for aarch64-apple-ios..."
cargo rustc --release $EXTRA_FLAGS -p livmo-ffi --lib --crate-type staticlib --target aarch64-apple-ios --manifest-path "$ROOT/Cargo.toml"

if [ "$BUILD_SIM" = "1" ]; then
  SIM_TARGET="aarch64-apple-ios-sim"
  if [ "$(uname -m)" = "x86_64" ]; then
    SIM_TARGET="x86_64-apple-ios"
  fi
  echo "Building livmo-ffi staticlib for simulator ($SIM_TARGET)..."
  cargo rustc --release $EXTRA_FLAGS -p livmo-ffi --lib --crate-type staticlib --target "$SIM_TARGET" --manifest-path "$ROOT/Cargo.toml"
fi

echo "Regenerating UniFFI Swift bindings..."
cargo build $EXTRA_FLAGS -p livmo-ffi --manifest-path "$ROOT/Cargo.toml"
HOST_LIB="$ROOT/target/debug/liblivmo_ffi.dylib"
if [ ! -f "$HOST_LIB" ]; then
  HOST_LIB="$ROOT/target/debug/liblivmo_ffi.so"
fi

rm -rf "$BINDINGS_TMP"
mkdir -p "$BINDINGS_TMP"
(cd "$ROOT" && "$ROOT/target/debug/uniffi-bindgen" generate \
  --library "$HOST_LIB" \
  --language swift \
  --out-dir "$BINDINGS_TMP")

cp "$BINDINGS_TMP/livmo_ffi.swift" "$IOS_DIR/Sources/LivmoFFI/livmo_ffi.swift"
cp "$BINDINGS_TMP/livmo_ffiFFI.h" "$HEADERS_DIR/livmo_ffiFFI.h"
cp "$BINDINGS_TMP/livmo_ffiFFI.modulemap" "$HEADERS_DIR/module.modulemap"
rm -rf "$BINDINGS_TMP"

echo "Packaging LivmoFFI.xcframework..."
rm -rf "$XCFRAMEWORK_OUT"
IOS_LIB="$ROOT/target/aarch64-apple-ios/release/liblivmo_ffi.a"

if command -v xcodebuild >/dev/null 2>&1; then
  XC_ARGS=(-library "$IOS_LIB" -headers "$HEADERS_DIR")
  if [ "$BUILD_SIM" = "1" ]; then
    SIM_LIB="$ROOT/target/$SIM_TARGET/release/liblivmo_ffi.a"
    XC_ARGS+=(-library "$SIM_LIB" -headers "$HEADERS_DIR")
  fi
  xcodebuild -create-xcframework "${XC_ARGS[@]}" -output "$XCFRAMEWORK_OUT"
else
  # Minimal XCFramework layout for xtool on Linux when Darwin SDK is provided
  SLICE_DIR="$XCFRAMEWORK_OUT/ios-arm64"
  mkdir -p "$SLICE_DIR/Headers"
  cp "$IOS_LIB" "$SLICE_DIR/liblivmo_ffi.a"
  cp "$HEADERS_DIR/livmo_ffiFFI.h" "$SLICE_DIR/Headers/"
  cp "$HEADERS_DIR/module.modulemap" "$SLICE_DIR/Headers/"
  cat > "$XCFRAMEWORK_OUT/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>AvailableLibraries</key>
	<array>
		<dict>
			<key>BinaryPath</key>
			<string>liblivmo_ffi.a</string>
			<key>HeadersPath</key>
			<string>Headers</string>
			<key>LibraryIdentifier</key>
			<string>ios-arm64</string>
			<key>LibraryPath</key>
			<string>liblivmo_ffi.a</string>
			<key>SupportedArchitectures</key>
			<array>
				<string>arm64</string>
			</array>
			<key>SupportedPlatform</key>
			<string>ios</string>
		</dict>
	</array>
	<key>CFBundlePackageType</key>
	<string>XFWK</string>
	<key>XCFrameworkFormatVersion</key>
	<string>1.0</string>
</dict>
</plist>
PLIST
fi

echo "Done. XCFramework created at $XCFRAMEWORK_OUT"
