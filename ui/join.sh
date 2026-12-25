#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../target
cat $(grep -o '[a-z]*\.js' order.json) > ../target/ui.js
