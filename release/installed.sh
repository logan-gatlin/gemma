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
try() { local name=$1; shift; "${clean[@]}" timeout 1800 "$@" > "$out/$name.log" 2>&1 || fail "$name"; }
starts() { grep -c "/bun\.js .*\.beat$" "$place/starts"; }
cards() { local name=$1; shift; bun release/cards.js "$place/heard" "$projects/$name" "$@" > "$out/cards.log" || fail "in $name: $(paste -sd ' ' "$out/cards.log")"; }
edit() {
  rm -rf "$place/heard"; mkdir "$place/heard"
  "${clean[@]}" env -C "$1" "$gemma" >> "$out/editor.log" 2>&1 & editor=$!
  soon 180 timeout 10 xdotool search --onlyvisible --name . windowmove 0 0 windowsize 1600 1000 || fail "no window opens"
}
allow() {
  local list="$home/.local/state/gemma/trusted.json" folder
  mkdir -p "${list%/*}"
  for folder; do printf '{"folder": "%s", "id": "%s", "files": ["workspace.json"]}\n' "$folder" "$(stat -c '%i %.9W' "$folder")"; done | paste -sd , | sed 's/.*/[&]/' > "$list"
}
shut() { kill -0 $editor 2> /dev/null || fail "the editor ends by itself"; kill $editor; wait $editor || true; }

Xvfb -displayfd 3 -nolisten tcp -dpi 96 -screen 0 1600x1000x24 3> "$place/display" 2> /dev/null &
soon 60 test -s "$place/display"
DISPLAY=:$(cat "$place/display"); export DISPLAY
clean=(env -C "$home" -i PATH=/usr/bin:/bin HOME="$home" XDG_RUNTIME_DIR="$run" LANG=C.UTF-8 DISPLAY="$DISPLAY" GEMMA_SITE=http://127.0.0.1:9)

tar -xJf "$archive" -C "$place/new"
try install "$place"/new/Gemma-*/program/gemma install
rm -r "$place/new"
gemma="$home/.local/bin/gemma" program=$(dirname "$(readlink -f "$home/.local/bin/gemma")")
mv "$program/gemma-engine" "$program/engine"
printf '#!/bin/bash\necho "$PWD $*" >> "%s/starts"\nexec "%s/engine" "$@" > >(exec tee "%s/heard/$$")\n' "$place" "$program" "$place" > "$program/gemma-engine"
chmod +x "$program/gemma-engine"

shipped="$projects/Shipped" own="$projects/Own"
cp -r release/projects/Shipped "$projects/"
mkdir "$shipped/assets" "$shipped/images"
cp libraries/graphics/demos/clip.webm libraries/sound/demos/beat.flac tests/models/house.{obj,mtl} "$shipped/assets/"
cp tests/images/cutout.png "$shipped/images/"
allow "$shipped"
edit "$home"
sleep 3
import -window root "$out/start.png"
shown() { cards Shipped $1 film blur model bodies render; }
saved() { test -s "$shipped/$1"; }
lasts() { ffprobe -v error -select_streams "$1" -show_entries stream=duration -of csv=p=0 "$shipped/film.mp4"; }
loudest() { ffmpeg -nostdin -v error -i "$shipped/film.mp4" -af asetnsamples=4800,astats=metadata=1:reset=1,ametadata=print:key=lavfi.astats.Overall.RMS_level:file=- -f null - | sed -n 's/.*RMS_level=//p' | sort -g | tail -n 1; }
open() { timeout 10 xdotool mousemove 140 180 sleep 0.3 click 1; soon 20 saved level.json; }
soon 300 open || { shown 0; fail "the project does not open, or Save writes no level.json"; }
shown 180
for file in render.png film.mp4; do soon 300 saved $file || { shown 0; fail "Save writes no $file"; }; done
seen=$(lasts v || true) heard=$(lasts a || true)
awk -v seen="${seen:-0}" -v heard="${heard:-0}" 'BEGIN { exit !(seen > 0.5 && heard > seen - 0.1 && heard < seen + 0.1) }' || fail "film.mp4 has ${seen:-0} s of pictures and ${heard:-0} s of sound"
loud=$(loudest || true)
awk -v loud="${loud:--inf}" 'BEGIN { exit !(loud != "-inf" && loud + 0 > -40) }' || fail "film.mp4 is silent, its loudest part has ${loud:-no} dB"
begun=$(starts); sleep 5
shown 30
import -window root "$out/shipped.png"
[ "$(starts)" = "$begun" ] || fail "the engine starts again and again"
for _ in 1 2 3 4 5 6; do timeout 10 xdotool key space || true; sleep 0.7; done
shown 30
shut
cp -r release/projects/Own "$projects/"
allow "$shipped" "$own"
edit "$own"
cards Own 180
soon 180 test -s "$own/proof.txt" || { cards Own 0; fail "an own node gets no value"; }
cards Own 30
printf 'export const byte = (_part: number) => 871254;\n' > "$own/byte.ts"
soon 60 grep -qx 871254 "$own/proof.txt" || fail "the editor did not reload an imported file"
sed -i 's/String(byte(total))/String(byte(total) + 1)/' "$own/nodes/proof.ts"
soon 60 grep -qx 871255 "$own/proof.txt" || fail "the editor did not recheck an own node"
import -window root "$out/own.png"
soon 20 test -s "$own/tsconfig.json" || fail "an own node brings no tsconfig.json"
bun node_modules/typescript/bin/tsc -p "$own" > "$out/types.log" || fail "a code editor does not know the types of an own node: $(head -n 1 "$out/types.log")"
shut
mv "$program/engine" "$program/gemma-engine"

try picture "$gemma" export "$shipped" render image "$out/picture.png" --size 400x300
try film "$gemma" export "$shipped" blur image "$out/film.mp4" --frames 10
try square "$gemma" export "$own" square image "$out/square.png"
try page "$gemma" page "$shipped#render.image" "$out/page"
rm "$own/proof.txt"
try pack "$gemma" pack "$own" "$place/Own"
rm -r "$home"; mkdir "$home"
"${clean[@]}" "$place/Own" > "$out/alone.log" 2>&1 &
written() { find "$place" -name proof.txt -type f -size +0c | grep .; }
soon 180 written || fail "an exported program gets no value"
echo "$hash" > "$out/passed"
echo "$(basename "$archive") works when it is installed"
