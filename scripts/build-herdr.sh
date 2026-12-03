#!/bin/bash
# build-herdr.sh — herdr armv7s 构建（herdr.md §7 无 zig 配方脚本化）。
# 产物: herdr-src/target/armv7s-apple-ios/release/herdr
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN=nightly
export SDKROOT="$HOME/ios-tool/iPhoneOS10.3.sdk"
export IOS_SYSROOT="$SDKROOT"
export IPHONEOS_DEPLOYMENT_TARGET=10.3
export IOS_LD64="$HOME/ios-tool/x-ld64/bin/x86_64-apple-darwin13.4.0-ld"
export IOS_STUBDIR="$HOME/ios-tool"
export RUSTFLAGS="-C target-feature=-neon"
export TMPDIR="$HOME/homelab/tmp"   # 准则0: 构建/链接临时文件走根分区,不经 /tmp(usquota 边缘会顶穿工具后端)

cd "$HOME/homelab/herdr-ipad/herdr-src"
cargo build -Zbuild-std=panic_abort,core,std --target armv7s-apple-ios --release
BIN="$HOME/homelab/herdr-ipad/herdr-src/target/armv7s-apple-ios/release/herdr"
test -s "$BIN" || { echo "BUILD FAILED: $BIN missing/empty"; exit 1; }
ls -la "$BIN"
echo "HERDR BUILD OK"
