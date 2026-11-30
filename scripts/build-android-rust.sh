#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SDK_DIR="${ANDROID_HOME:-$HOME/Android/Sdk}"
NDK_DIR="${ANDROID_NDK_HOME:-$(ls -d "$SDK_DIR"/ndk/* 2>/dev/null | sort -V | tail -n 1)}"
JNI_OUT="$ROOT/android/app/src/main/jniLibs"
KOTLIN_OUT="$ROOT/android/app/src/main/java"

if [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

if [ -z "$NDK_DIR" ] || [ ! -d "$NDK_DIR" ]; then
  echo "Error: Android NDK not found under $SDK_DIR/ndk" >&2
  exit 1
fi

HOST_TAG="linux-x86_64"
TOOLCHAIN="$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG/bin"
EXTRA_FLAGS="${CARGO_EXTRA_FLAGS:-}"

mkdir -p "$JNI_OUT/arm64-v8a" "$JNI_OUT/armeabi-v7a" "$JNI_OUT/x86_64" "$JNI_OUT/x86"

echo "Building liblivmo_ffi.so for arm64-v8a, armeabi-v7a, x86_64 & x86 using NDK $NDK_DIR..."
CC_aarch64_linux_android="$TOOLCHAIN/aarch64-linux-android29-clang" \
AR_aarch64_linux_android="$TOOLCHAIN/llvm-ar" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/aarch64-linux-android29-clang" \
  cargo build --release $EXTRA_FLAGS -p livmo-ffi --target aarch64-linux-android --manifest-path "$ROOT/Cargo.toml"

CC_armv7_linux_androideabi="$TOOLCHAIN/armv7a-linux-androideabi29-clang" \
AR_armv7_linux_androideabi="$TOOLCHAIN/llvm-ar" \
CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$TOOLCHAIN/armv7a-linux-androideabi29-clang" \
  cargo build --release $EXTRA_FLAGS -p livmo-ffi --target armv7-linux-androideabi --manifest-path "$ROOT/Cargo.toml"

CC_x86_64_linux_android="$TOOLCHAIN/x86_64-linux-android29-clang" \
AR_x86_64_linux_android="$TOOLCHAIN/llvm-ar" \
CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$TOOLCHAIN/x86_64-linux-android29-clang" \
  cargo build --release $EXTRA_FLAGS -p livmo-ffi --target x86_64-linux-android --manifest-path "$ROOT/Cargo.toml"

CC_i686_linux_android="$TOOLCHAIN/i686-linux-android29-clang" \
AR_i686_linux_android="$TOOLCHAIN/llvm-ar" \
CARGO_TARGET_I686_LINUX_ANDROID_LINKER="$TOOLCHAIN/i686-linux-android29-clang" \
  cargo build --release $EXTRA_FLAGS -p livmo-ffi --target i686-linux-android --manifest-path "$ROOT/Cargo.toml"

cp "$ROOT/target/aarch64-linux-android/release/liblivmo_ffi.so" "$JNI_OUT/arm64-v8a/liblivmo_ffi.so"
cp "$ROOT/target/armv7-linux-androideabi/release/liblivmo_ffi.so" "$JNI_OUT/armeabi-v7a/liblivmo_ffi.so"
cp "$ROOT/target/x86_64-linux-android/release/liblivmo_ffi.so" "$JNI_OUT/x86_64/liblivmo_ffi.so"
cp "$ROOT/target/i686-linux-android/release/liblivmo_ffi.so" "$JNI_OUT/x86/liblivmo_ffi.so"

echo "Regenerating UniFFI Kotlin bindings..."
cargo build $EXTRA_FLAGS -p livmo-ffi --manifest-path "$ROOT/Cargo.toml"
(cd "$ROOT" && "$ROOT/target/debug/uniffi-bindgen" generate \
  --library "$ROOT/target/debug/liblivmo_ffi.so" \
  --language kotlin \
  --no-format \
  --out-dir "$KOTLIN_OUT")

echo "Done. jniLibs updated at $JNI_OUT"
