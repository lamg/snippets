#!/bin/sh
# Build the snippets server and its test binary with the Rattle compiler
# (Rust dialect, unproved builds: no proof terms are checked).
#
# Environment:
#   RATTLE_BIN  path to the `rattle` compiler (default: `rattle` on PATH,
#               as provided by `nix develop`)
#   RATTLE_LIB  directory holding the stdlib interface files
#               (core.rti, os.rti, access.rti, heap.rti, global.rti,
#               alloc.rti, std.rti)
#   OUT_DIR     output directory (default: build/)
#   RELEASE     if set to 1, build with -O3 (production optimization)
set -eu

cd "$(dirname "$0")/.."

RATTLE_BIN=${RATTLE_BIN:-rattle}
OUT_DIR=${OUT_DIR:-build}
OPT_FLAGS=""
if [ "${RELEASE:-0}" = "1" ]; then
  OPT_FLAGS="-O3"
fi

if [ -z "${RATTLE_LIB:-}" ]; then
  echo "error: RATTLE_LIB is not set (run inside 'nix develop', or point it at the directory with the .rti files)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"

build_crate() {
  name=$1
  root=$2
  output=$3
  # shellcheck disable=SC2086 # word splitting of $OPT_FLAGS is intended
  "$RATTLE_BIN" build --unproved $OPT_FLAGS \
    --crate-name "$name" \
    --output "$OUT_DIR/$output" \
    --library-crates core,os,access,heap,global,alloc,std \
    core="$RATTLE_LIB/core.rti" \
    os="$RATTLE_LIB/os.rti" \
    access="$RATTLE_LIB/access.rti" \
    heap="$RATTLE_LIB/heap.rti" \
    global="$RATTLE_LIB/global.rti" \
    alloc="$RATTLE_LIB/alloc.rti" \
    std="$RATTLE_LIB/std.rti" \
    "$name=$root,core,std"
}

build_crate snippets src/main.rs snippets
build_crate snippets_tests src/tests_main.rs snippets-tests
