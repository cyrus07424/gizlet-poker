#!/bin/sh
# Builds the handheld package, dist/<id>-<version>-aarch64-unknown-linux-gnu-lite.gzl, on a Mac or
# any host with zig: the gizlet-os build links Gizlet runtime 1's raylib and reads the controls from
# evdev. Needs zig, the Rust target aarch64-unknown-linux-gnu, Python 3.11 or newer (PYTHON) and
# runtime 1's raylib as GIZLET_RAYLIB_LIB/libraylib.so: copy a handheld's
# /data/device/runtime/1/lib/libraylib.so.600 under that name, or build it with gizlet/os's
# `bazel build --config=rk3326 //runtime:raylib`.
set -eu
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
: "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
[ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || { echo "no libraylib.so in $GIZLET_RAYLIB_LIB" >&2; exit 1; }
target=aarch64-unknown-linux-gnu

# bindgen reads raylib.h for the device: give it zig's glibc headers.
zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
inc=$zig_lib/libc/include
[ -d "$inc/generic-glibc" ] || { echo "zig's glibc headers are missing under $inc" >&2; exit 1; }
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
cargo build --release --locked --target "$target" --features gizlet-os

stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/bin"
cp "${CARGO_TARGET_DIR:-target}/$target/release/poker" "$stage/bin/"
"${PYTHON:-python3}" scripts/pack.py "$root" "$stage" "$root/dist"
