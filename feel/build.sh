#!/usr/bin/env bash
set -euo pipefail
what=${1:-}
if [ -n "$what" ]; then
  commit=$(git rev-parse --short "$what^{commit}") tree=$commit said="commit $commit"
else
  commit=$(git rev-parse --short HEAD) said="commit $(git rev-parse --short HEAD)"
  index=$(mktemp /var/tmp/gemma-feel-index-XXXXXX)
  trap 'rm -f "$index"' EXIT
  cp "$(git rev-parse --git-path index)" "$index"
  export GIT_INDEX_FILE=$index
  git add -A
  tree=$(git write-tree)
  git diff --cached --quiet HEAD -- . ':!feel' ':!justfile' || said+=" with changes"
fi
key=$(git ls-tree -r "$tree" | grep -vP '\t(feel/|tests/|justfile$)' | sha256sum | cut -c 1-12)
file=target/feel/shipped/$key.tar.xz
mkdir -p target/feel/shipped
if [ ! -s "$file" ]; then
  echo "Building the release of $said" >&2
  make=(bash feel/ship.sh "$file" "$(git log -1 --format=%ct "$commit")" ${what:+"$commit"})
  if command -v burst > /dev/null; then make=(burst --remote --out "$file" -- "${make[@]}"); fi
  unset GIT_INDEX_FILE
  "${make[@]}" >&2
fi
printf '%s\n' "$file" "$said"
