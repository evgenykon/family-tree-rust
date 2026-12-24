#!/usr/bin/env bash
# Собирает Rust-ядро под iOS (устройство + симулятор) и упаковывает в XCFramework.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

OUT_DIR="$ROOT/ios/build"
XCFRAMEWORK="$OUT_DIR/FamilyTreeFFI.xcframework"

rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios >/dev/null 2>&1 || true

cargo build --release -p family-tree-ffi --target aarch64-apple-ios
cargo build --release -p family-tree-ffi --target aarch64-apple-ios-sim
cargo build --release -p family-tree-ffi --target x86_64-apple-ios

mkdir -p "$OUT_DIR" "$ROOT/target/sim-universal"
rm -rf "$XCFRAMEWORK"

lipo -create \
    "$ROOT/target/aarch64-apple-ios-sim/release/libfamily_tree_ffi.a" \
    "$ROOT/target/x86_64-apple-ios/release/libfamily_tree_ffi.a" \
    -output "$ROOT/target/sim-universal/libfamily_tree_ffi.a"

xcodebuild -create-xcframework \
    -library "$ROOT/target/aarch64-apple-ios/release/libfamily_tree_ffi.a" \
    -library "$ROOT/target/sim-universal/libfamily_tree_ffi.a" \
    -output "$XCFRAMEWORK" >/dev/null

echo "OK: $XCFRAMEWORK"
