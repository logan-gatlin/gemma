#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=target/shipping
mkdir -p "$work/cargo"
bun release/prepare.js "$work"
exec bwrap --die-with-parent --unshare-pid --bind "$work/root" / --bind "$PWD" /build \
  --ro-bind "$(rustc --print sysroot)" /rust --ro-bind /etc/resolv.conf /etc/resolv.conf \
  --proc /proc --dev /dev --tmpfs /tmp --clearenv --setenv HOME /tmp --setenv PATH /rust/bin:/usr/bin \
  --setenv LANG C.UTF-8 --chdir /build bash release/inside.sh "$@"
