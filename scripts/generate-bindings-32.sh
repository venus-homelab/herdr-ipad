#!/usr/bin/env bash
# Regenerate ghostty-vt FFI bindings for the 32-bit target.
# MUST be done with the armv7s target: bindings generated on a 64-bit host
# produce wrong struct layouts (bindgen layout assertions then fail, and
# mis-sized FFI structs SIGSEGV in zig code at runtime).
set -euo pipefail
cd "$(dirname "$0")/../herdr-src"
SDK="${SDKROOT:?set SDKROOT to the iPhoneOS SDK path}"
"${BINDGEN:-bindgen}" vendor/libghostty-vt/include/ghostty/vt.h \
  --allowlist-type 'Ghostty.*' \
  --allowlist-function 'ghostty_.*' \
  --allowlist-var 'GHOSTTY_.*' \
  --with-derive-default \
  --output crates/ghostty-vt/src/bindings.rs \
  -- -Ivendor/libghostty-vt/include -isysroot "$SDK" -target armv7s-apple-ios10.3
