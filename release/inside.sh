#!/usr/bin/env bash
set -euo pipefail
date=$1 system=$2 work=$(realpath "$3") target=$4 bun=bun-$2-x64-baseline.zip
media=$work/$system/media
export CARGO_TARGET_DIR=$work/build CONST_RANDOM_SEED=Gemma LIBCLANG_PATH=/usr/lib/llvm-14/lib
if [[ $system == windows || $system == macos ]]; then
  cargo build --locked --offline -p gemma-icons
  icons=$CARGO_TARGET_DIR/debug/gemma-icons
fi
if [[ $system == windows ]]; then
  tool=x86_64-w64-mingw32 name=x86_64_pc_windows_gnullvm
  export "CC_$name=$tool-clang" "CXX_$name=$tool-clang++" "AR_$name=llvm-ar" "RC_$name=$tool-windres" "WINDRES=$tool-windres"
  export "CARGO_TARGET_${name^^}_LINKER=$tool-clang" "BINDGEN_EXTRA_CLANG_ARGS_$name=--target=$tool -isystem /mingw/$tool/include -D__AMXINTRIN_H"
  export "CARGO_TARGET_${name^^}_RUSTFLAGS=-Clink-arg=-Wl,--no-insert-timestamp"
  export "FFMPEG_DIR=$media-work/read"
  "$icons" "$work/Gemma.ico"
  printf '1 ICON "%s/Gemma.ico"\n' "$work" > "$work/Gemma.rc"
  export GEMMA_ICON="$work/Gemma.o"
  "$WINDRES" -i "$work/Gemma.rc" -O coff -o "$GEMMA_ICON"
elif [[ $system == macos ]]; then
  bun=bun-darwin-aarch64.zip
  export LIBCLANG_PATH="$(dirname "$(dirname "$(xcrun -f clang)")")/lib" FFMPEG_DIR="$media-work/read"
  export CFLAGS_aarch64_apple_darwin="-ffile-prefix-map=$PWD=/build" CXXFLAGS_aarch64_apple_darwin="-ffile-prefix-map=$PWD=/build"
  export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="--remap-path-prefix=$PWD=/build -Clink-arg=-Wl,-rpath,@executable_path/lib"
  "$icons" "$work/Gemma.iconset"
  iconutil -c icns "$work/Gemma.iconset" -o "$work/Gemma.icns"
else
  export "PKG_CONFIG_PATH=$media-work/read/lib/pkgconfig"
fi
export "GEMMA_BUN_ARCHIVE=$work/tools/$bun"
seal=$media/$(cat release/media.sh release/va.c release/parts.json | shasum -a 256 | cut -d ' ' -f 1)
if [[ ! -e $seal ]]; then
  bash release/media.sh "$work/sources" "$media-work" "$media" "$system"
  touch "$seal"
fi
cargo build --release --locked --offline --target "$target" --features gemma/shipped -p gemma -p gemma-film -p gemma-live -p gemma-start
exec bun release/pack.js "$date" "$system" "$3" "$target"
