#!/bin/sh
set -eu

fail() {
  printf '%s\n' "$*" >&2
  exit 1
}

main() {
  [ "$(uname -s) $(uname -m)" = "Linux x86_64" ] || fail "Gemma runs on Linux with a 64-bit Intel or AMD processor."
  [ "$(id -u)" != 0 ] || fail "Please run this without sudo. Gemma is installed for one person."
  glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | cut -d ' ' -f 2)
  [ -n "$glibc" ] && [ "$(printf '%s\n' 2.35 "$glibc" | sort -V | head -n 1)" = 2.35 ] ||
    fail "This system is too old for Gemma. It needs Ubuntu 22.04, Debian 12, Fedora 36 or anything newer."
  command -v xz >/dev/null || fail "Please install xz first. It unpacks Gemma."
  work=$(mktemp -d "${TMPDIR:-/var/tmp}/gemma.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  printf 'Loading Gemma %s, %s MB\n' "@name@" "@size@"
  if command -v curl >/dev/null; then
    curl -f -L --progress-bar -o "$work/gemma.tar.xz" "@url@"
  elif command -v wget >/dev/null; then
    wget -q --show-progress -O "$work/gemma.tar.xz" "@url@"
  else
    fail "Please install curl first. It loads Gemma."
  fi || fail "Gemma could not be loaded. Please try again."
  printf '%s  %s\n' "@sha256@" "$work/gemma.tar.xz" | sha256sum -c --status - || fail "Gemma arrived damaged. Please try again."
  tar -xJf "$work/gemma.tar.xz" -C "$work"
  program="$work/Gemma-@name@/program/gemma"
  absent=$(ldd "$program" | sed -n 's/^[[:space:]]*\(.*\) => not found$/\1/p' | tr '\n' ' ')
  [ -z "$absent" ] || fail "Gemma needs these libraries: $absent
Please install them and run this again."
  "$program" install
}

main
