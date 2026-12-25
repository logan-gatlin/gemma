set -euo pipefail
rustup target add wasm32-unknown-unknown
RUSTFLAGS="--remap-path-prefix=$PWD= --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" cargo build --release --locked -p gemma-page --features shipped --target wasm32-unknown-unknown
mkdir -p target/website-engine
made=target/wasm32-unknown-unknown/release/gemma_page
cp $made.wasm target/website-engine/
cut -d: -f2- $made.d | tr ' ' '\n' | sed "s|^$PWD/||" | grep '^[^/].*\.rs$' | sort -u | xargs sha256sum Cargo.lock > target/website-engine/sources
