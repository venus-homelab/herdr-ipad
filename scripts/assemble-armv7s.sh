#!/bin/bash
# Assemble libghostty-vt.a for armv7s-apple-ios.
#
# zig 0.16 cannot read or write arm32 Mach-O objects: its object layer is
# 64-bit only (static-library assembly silently emits an empty archive, and
# injecting our wuffs object trips "failed to parse TBD file"). But zig CAN
# emit text assembly (-femit-asm), and assembly has no format-version trap:
# the repo's cc-wrapper (real Apple-target clang) assembles it, and darwin-ar
# merges it with the cc-wrapper-built wuffs object.
set -eu

ZIG=${ZIG:?ZIG not set}                 # zig 0.16 binary
VT_DIR=${VT_DIR:?}                      # vendor/libghostty-vt
OUT_A=${OUT_A:?}                        # output archive path
WUFFS_O=${WUFFS_PREBUILT:?}             # cc-wrapper-built wuffs-v0.4.c object
CC=${CC:?}                              # repo cc-wrapper.sh
DARWIN_AR=${DARWIN_AR:?}                # repo darwin-ar

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

cd "$VT_DIR"

# 1. verbose zig build to capture the authoritative module command line for
#    the static lib (its -M/--dep sequence is generated, not hand-writable).
OPT="${OPTIMIZE:-ReleaseFast}"
env -u HTTP_PROXY -u HTTPS_PROXY -u http_proxy -u https_proxy ZIG="$ZIG" \
  ZIG_GLOBAL_CACHE_DIR=/tmp/zig-cache \
  "$ZIG" build --prefix "$TMP/prefix" -Demit-lib-vt -Doptimize="$OPT" \
  -Dsimd=false -Dtarget=arm-ios \
  -Dversion-string="$(tr -d '\n' < VERSION)" -Demit-xcframework=false \
  --verbose 2>&1 | grep 'build-lib' | grep -- '-static' | tail -1 > "$TMP/raw.txt"
RAW=$(cat "$TMP/raw.txt")
[ -n "$RAW" ] || { echo "assemble-armv7s: no static build-lib command captured" >&2; exit 1; }

# 2. transform into build-obj + emit text assembly
CMD=$(printf '%s' "$RAW" | sed \
  -e "s|^[^ ]*zig build-lib|$ZIG build-obj|" \
  -e 's| --listen=-||' \
  -e 's| -dynamic||g' -e 's| -static||g' \
  -e 's| --version "[^"]*"||g' -e 's| --version [^ ]*||g' \
  -e 's| -install_name "[^"]*"||g' -e 's| -install_name [^ ]*||g' \
  -e 's| -headerpad_max_install_names||g' \
  -e 's| -fcompiler-rt||g' -e 's| -fubsan-rt||g')
env -u HTTP_PROXY -u HTTPS_PROXY -u http_proxy -u https_proxy ZIG="$ZIG" \
  ZIG_GLOBAL_CACHE_DIR=/tmp/zig-cache \
  bash -c "$CMD -fno-emit-bin -femit-asm=$TMP/vt.s"

# 3. assemble with clang at the armv7s target (cc-wrapper is pinned to
#    armv7; rustc's objects are armv7s and ld64 rejects the mismatch)
clang -target armv7s-apple-ios10.3 -isysroot "${IOS_SYSROOT:?}" \
  -c "$TMP/vt.s" -O2 -o "$TMP/vt.o"

# 4. merge with the wuffs object into the final archive
# (fresh: darwin-ar rcs is append-mode, a stale archive would keep members)
rm -f "$OUT_A"
"$DARWIN_AR" rcs "$OUT_A" "$TMP/vt.o" "$WUFFS_O"
echo "assemble-armv7s: wrote $OUT_A ($(stat -c %s "$OUT_A") bytes)"
