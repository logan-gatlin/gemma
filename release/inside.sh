#!/usr/bin/env bash
set -euo pipefail
work=$PWD/target/shipping
seal=$work/media/$(cat release/media.sh release/va.c release/parts.json | sha256sum | cut -d ' ' -f 1)
if [[ ! -e $seal ]]; then
  bash release/media.sh "$work/sources" "$work/media-work" "$work/media"
  touch "$seal"
fi
export CARGO_HOME=$work/cargo CARGO_TARGET_DIR=$work/build
export LIBCLANG_PATH=/usr/lib/llvm-14/lib PKG_CONFIG_PATH=$work/media-work/read/lib/pkgconfig
cargo build --release --locked --features gemma/shipped -p gemma -p gemma-film -p gemma-live -p gemma-start
exec "$work/build/release/gemma-engine" release/pack.js "$@"
