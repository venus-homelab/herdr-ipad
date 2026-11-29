#!/bin/bash
# Rust -> iOS armv7s link driver.
# Mirrors tools/cc-wrapper.sh's ld64 invocation (the proven always-true-linker
# posture): rustc hands us the object files + -o; we drive x-ld64 directly.
# rustc emits clang-driver-style flags (-target, -nodefaultlibs, -Wl,a,b) that
# ld64 must not see raw: filter/expand exactly like cc-wrapper does for make.
set -u
LD64="${IOS_LD64:-$HOME/ios-tool/x-ld64/bin/x86_64-apple-darwin13.4.0-ld}"

# temporary link telemetry
printf '%s\n' "$*" >> /tmp/link-args.log 2>/dev/null || true
STUBDIR="${IOS_STUBDIR:-$HOME/ios-tool}"

# x-ld64 is a Linux-hosted cctools build; its own shared libs live here.
export LD_LIBRARY_PATH="$HOME/ios-tool/x-libdispatch/lib:$HOME/ios-tool/x-tapi/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

ARGS=()
while [ $# -gt 0 ]; do
  a="$1"
  case "$a" in
    -target) shift 2; continue ;;        # clang driver flag + its value; ld64 gets -arch/-platform_version below
    -target*) ;;                         # joined form -target=...
    -nodefaultlibs|-nostdlib|-v) ;;      # driver flags
    -lgcc_s|-lgcc|-lc|-lm|-lpthread|-ldl|-lrt|-lutil|-lresolv|-lintl|-latomic)
      ;;                                 # all inside libSystem on Darwin
    -Wl,*)                               # split GNU grouping into ld64 words
      IFS=, read -r -a _wl <<< "${a#-Wl,}"
      for _f in "${_wl[@]}"; do ARGS+=("$_f"); done ;;
    *) ARGS+=("$a") ;;
  esac
  shift
done

exec "$LD64" -arch armv7s -platform_version ios 10.3 10.3 \
  -undefined dynamic_lookup -L"$STUBDIR" -lSystem \
  -e _main "${ARGS[@]}"
