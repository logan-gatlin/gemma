#!/usr/bin/env bash
set -euo pipefail
out=$(realpath -m "$1") date=$2 commit=${3:-}
mkdir -p "$(dirname "$out")"
if [ -n "$commit" ]; then
  there=/var/tmp/gemma-before/$commit
  mkdir -p "$there/target"
  git archive "$commit" | tar xmf - -C "$there"
  if [ -d target/shipping ] && [ ! -d "$there/target/shipping" ]; then cp -a --reflink=auto target/shipping "$there/target/"; fi
  cd "$there"
fi
bun release/build.js "$date" > "$out.log" 2>&1 || { tail -n 40 "$out.log" >&2; exit 1; }
cp target/shipped/Gemma-*.tar.xz "$out"
