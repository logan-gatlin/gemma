set -euo pipefail
rustup target add wasm32-unknown-unknown
cargo build --release --locked -p gemma-page --target wasm32-unknown-unknown
mkdir -p target/website-engine
cp target/wasm32-unknown-unknown/release/gemma_page.wasm target/website-engine/
