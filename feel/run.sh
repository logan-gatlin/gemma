#!/usr/bin/env bash
set -euo pipefail
bash src/shot/screen.sh >&2
CARGO_PROFILE_DEV_OPT_LEVEL=1 cargo build --quiet --locked -p gemma-feel
timeout 1500 target/debug/gemma-feel "$@"
