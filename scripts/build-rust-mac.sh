#!/usr/bin/env bash
# Собирает Rust-ядро под macOS (arm64 + x86_64) и упаковывает в XCFramework.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

OUT_DIR="$ROOT/ios/build"
XCFRAMEWORK="$OUT_DIR/FamilyTreeFFI-macOS.xcframework"

rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1 || true

cargo build --release -p family-tree-ffi --target aarch64-apple-darwin
cargo build --release -p family-tree-ffi --target x86_64-apple-darwin

mkdir -p "$OUT_DIR" "$ROOT/target/mac-universal"
rm -rf "$XCFRAMEWORK"

lipo -create \
    "$ROOT/target/aarch64-apple-darwin/release/libfamily_tree_ffi.a" \
    "$ROOT/target/x86_64-apple-darwin/release/libfamily_tree_ffi.a" \
    -output "$ROOT/target/mac-universal/libfamily_tree_ffi.a"

xcodebuild -create-xcframework \
    -library "$ROOT/target/mac-universal/libfamily_tree_ffi.a" \
    -output "$XCFRAMEWORK" >/dev/null

echo "OK: $XCFRAMEWORK"
