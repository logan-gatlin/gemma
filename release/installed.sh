#!/usr/bin/env bash
set -euo pipefail
archive=$1 out=$(realpath -m "$2") hash=$(sha256sum "$1" | cut -d ' ' -f 1)
rm -rf "$out"; mkdir -p "$out"
bash src/shot/screen.sh
place=$(mktemp -d /var/tmp/gemma-installed.XXXXXX)
trap 'jobs -p | xargs -r kill 2> /dev/null || true; wait; rm -rf "$place"' EXIT
home="$place/Zoë & Jürgen" run="$place/run" projects="$place/Zoë & Jürgen/Documents/Gemma/Projects"
mkdir -p "$projects" "$place/new"; mkdir -m 700 "$run"
fail() { echo "The installed Gemma fails: $*" >&2; [ -z "${DISPLAY-}" ] || import -window root "$out/failed.png"; tail -n 20 "$out"/*.log >&2; exit 1; }
soon() { local end=$((SECONDS + $1)); shift; until "$@" > /dev/null 2>&1; do [ $SECONDS -lt $end ] || return 1; sleep 0.2; done; }
try() { local name=$1; shift; "${clean[@]}" timeout 90 "$@" > "$out/$name.log" 2>&1 || fail "$name"; }
starts() { grep -c "/Projects/.*\.beat$" "$place/starts"; }
edit() {
  "${clean[@]}" env -C "$1" "$gemma" >> "$out/editor.log" 2>&1 & editor=$!
  soon 30 xdotool search --onlyvisible --name . windowmove 0 0 windowsize 1600 1000 || fail "no window opens"
}
shut() { kill -0 $editor 2> /dev/null || fail "the editor ends by itself"; kill $editor; wait $editor || true; }

Xvfb -displayfd 3 -nolisten tcp -dpi 96 -screen 0 1600x1000x24 3> "$place/display" 2> /dev/null &
soon 10 test -s "$place/display"
DISPLAY=:$(cat "$place/display"); export DISPLAY
clean=(env -C "$home" -i PATH=/usr/bin:/bin HOME="$home" XDG_RUNTIME_DIR="$run" LANG=C.UTF-8 DISPLAY="$DISPLAY" GEMMA_SITE=http://127.0.0.1:9)

tar -xJf "$archive" -C "$place/new"
try install "$place"/new/Gemma-*/program/gemma install
rm -r "$place/new"
gemma="$home/.local/bin/gemma" program=$(dirname "$(readlink -f "$home/.local/bin/gemma")")
mv "$program/gemma-engine" "$program/engine"
printf '#!/bin/sh\necho "$PWD $*" >> "%s/starts"\nexec "%s/engine" "$@"\n' "$place" "$program" > "$program/gemma-engine"
chmod +x "$program/gemma-engine"

shipped="$projects/Shipped" own="$projects/Own"
cp -r release/projects/Shipped "$projects/"
mkdir "$shipped/assets"
cp libraries/graphics/demos/clip.webm libraries/sound/demos/beat.flac tests/models/house.obj "$shipped/assets/"
edit "$home"
sleep 3
import -window root "$out/start.png"
xdotool mousemove 400 250 sleep 0.3 click 1
for file in level.json render.png film.mp4; do soon 40 test -s "$shipped/$file" || fail "Save writes no $file"; done
begun=$(starts); sleep 5
import -window root "$out/shipped.png"
[ "$(starts)" = "$begun" ] || fail "the engine starts again and again"
shut
cp -r release/projects/Own "$projects/"
edit "$own"
soon 40 test -s "$own/proof.txt" || fail "an own node gets no value"
import -window root "$out/own.png"
shut
mv "$program/engine" "$program/gemma-engine"

try picture "$gemma" export "$shipped" render image "$out/picture.png" --size 400x300
try film "$gemma" export "$shipped" blur image "$out/film.mp4" --frames 10
try square "$gemma" export "$own" square image "$out/square.png"
try page "$gemma" page "$shipped#render.image" "$out/page"
try pack "$gemma" pack "$own" "$place/Own"
rm -r "$home"; mkdir "$home"
"${clean[@]}" "$place/Own" > "$out/alone.log" 2>&1 &
written() { find "$place" -name proof.txt | grep .; }
soon 40 written || fail "an exported program gets no value"
echo "$hash" > "$out/passed"
echo "$(basename "$archive") works when it is installed"
