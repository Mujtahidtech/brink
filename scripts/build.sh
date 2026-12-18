#!/bin/sh
# Builds Haffa. Arguments go to `tauri build`.
#
#     scripts/build.sh --bundles app --no-sign
#
# rustc writes the full path of every source file that can panic into the binary, which would
# put the builder's user name and folders in the app. Here those paths get neutral names, and the
# linker leaves out the list of object files it keeps for debuggers (-S), which has them too.
# scripts/check-bundle.sh checks the result.
set -eu
cd "$(dirname "$0")/.."
sep=$(printf '\037')
# The last one that matches wins, so the widest goes first.
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build${sep}--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo${sep}--remap-path-prefix=$(pwd -P)=/haffa${sep}-Clink-arg=-Wl,-S"
export CARGO_ENCODED_RUSTFLAGS
exec pnpm exec tauri build "$@"
