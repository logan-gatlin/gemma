#!/usr/bin/env bash
set -euo pipefail
date=$1 system=$2 target=$3 work=$PWD/target/shipping
media=$work/$system/media
export CARGO_TARGET_DIR=$work/build CONST_RANDOM_SEED=Gemma LIBCLANG_PATH=/usr/lib/llvm-14/lib
if [[ $system == windows ]]; then
  tool=x86_64-w64-mingw32 name=x86_64_pc_windows_gnullvm
  export "CC_$name=$tool-clang" "CXX_$name=$tool-clang++" "AR_$name=llvm-ar" "RC_$name=$tool-windres" "WINDRES=$tool-windres"
  export "CARGO_TARGET_${name^^}_LINKER=$tool-clang" "BINDGEN_EXTRA_CLANG_ARGS_$name=--target=$tool -isystem /mingw/$tool/include -D__AMXINTRIN_H"
  export "CARGO_TARGET_${name^^}_RUSTFLAGS=-Clink-arg=-Wl,--no-insert-timestamp"
  export "FFMPEG_DIR=$media-work/read"
else
  export "PKG_CONFIG_PATH=$media-work/read/lib/pkgconfig"
fi
export "GEMMA_BUN_ARCHIVE=$work/tools/bun-$system-x64-baseline.zip"
seal=$media/$(cat release/media.sh release/va.c release/parts.json | sha256sum | cut -d ' ' -f 1)
if [[ ! -e $seal ]]; then
  bash release/media.sh "$work/sources" "$media-work" "$media" "$system"
  touch "$seal"
fi
cargo build --release --locked --offline --target "$target" --features gemma/shipped -p gemma -p gemma-film -p gemma-live -p gemma-start
exec bun release/pack.js "$date" "$system" "$target"
