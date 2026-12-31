set -euo pipefail
out=$PWD/$1 make=$PWD/website/make; shift
rm -rf "$out"; mkdir -p "$out"
export CARGO_PROFILE_DEV_OPT_LEVEL=1
cargo build --quiet --locked --bin gemma
cargo build --quiet --locked -p gemma-film
gemma=$PWD/target/debug/gemma
export TMPDIR=/var/tmp
house=$(mktemp -d -t gemma-website-XXXXXX)
mkdir -p "$house"/{run,cache,Documents/Gemma/Projects}; chmod 700 "$house/run"
trap 'jobs -p | xargs -r kill 2>/dev/null || true; until rm -rf "$house" 2>/dev/null; do sleep 0.2; done' EXIT
trap 'exit 1' HUP INT TERM
home() { env -i PATH="$PATH" HOME="$house" TMPDIR="$house" XDG_RUNTIME_DIR="$house/run" XDG_CACHE_HOME="$house/cache" LANG=C.UTF-8 ALSA_CONFIG_PATH=/dev/null ${DISPLAY:+DISPLAY="$DISPLAY"} "$@"; }

cards() {
  home "$gemma" kinds --told > "$out/told.json"
  mkdir -p "$house/shots"
  for _ in 1 2 3 4; do
    bun "$make/cards.js" shots "$house/shots" "$@" | while read -r line; do "$gemma" shot $line --out "$house/shots" < /dev/null | grep -v '  [0-9]*x[0-9]*$' || true; done
  done
  python3 "$make/cut.py" "$house/shots" "$out" "$@" > "$out/sizes.json"
}

fall() {
  bun "$make/drop.js" "$out"
  bun "$make/tag.js" "$out"
  bun "$make/title.js" "$out" "$house"
  avifenc -d 8 -y 444 --cicp 1/13/1 -r full -q 42 -s 0 -a tune=ssim "$house/title.png" "$out/title.avif" > /dev/null
  whole fall 45 3450 2363 250 37 0.522 2949 1464 1859 3 84 326
}
tide() {
  whole tide 15 3260 2363 360 37 0.697 -2320 1608 1904 12 736 762
}
chapters() { bun "$make/chapters.js" "$out"; }
still() { magick "$1" -resize "$3" "$house/still.png"; avifenc -d 8 -q "$4" -s 4 "$house/still.png" "$out/$2.avif" > /dev/null; }

window() {
  rm -rf "$house"/Documents/Gemma/Projects/* "$house"/.local/state
  cp -r "$make/projects/$1" "$house/Documents/Gemma/Projects/$1"
  size=$2
  bun -e 'const [path, by] = process.argv.slice(-2), kept = await Bun.file(path).json(), { at = {}, ...more } = JSON.parse(by); for (const id in at) kept.nodes[id].at = at[id]; await Bun.write(path, JSON.stringify({ ...kept, ...more }))' "$house/Documents/Gemma/Projects/$1/workspace.json" "${4:-{\}}"
  Xvfb -displayfd 3 -nolisten tcp -dpi 96 -screen 0 "${2%x*}x$((${2#*x} + 20))x24" 3> "$house/display" 2> /dev/null &
  until [ -s "$house/display" ]; do sleep 0.1; done
  DISPLAY=:$(cat "$house/display"); export DISPLAY
  home GPUI_X11_SCALE_FACTOR="$3" "$gemma" > "$house/$1.log" 2>&1 &
  until xdotool search --onlyvisible --name . windowmove 0 0 windowsize ${2/x/ } > /dev/null 2>&1; do sleep 0.2; done
  sleep 5
}
hand() { printf '%s\n' "$@" | python3 "$make/hand.py" "$DISPLAY" > /dev/null; }
shut() { jobs -p | xargs -r kill 2> /dev/null || true; wait || true; rm -f "$house/display"; unset DISPLAY; }

whole() {
  local name=$1 rest=$2 wide=$3 high=$4 left=$5 top=$6 zoom=$7 x=$8 y=$9 seam=${10} soft=${11} free=${12} by=${13}
  for column in 0 1; do for row in 0 1 2; do
    local tops=(576 1150 1800) sides=($((left + 960)) $((left + wide - 960)))
    window "$name" 3840x2400 2 "$(bun -p "JSON.stringify({ view: { zoom: $zoom, center: [$x + (${sides[column]} - 1920) / $zoom, $y + (${tops[row]} - 1200) / $zoom] } })")"
    hand "to 500 340 0" down up "to $free $by 0" "wait $rest" "to $((free + 6)) $by 0.2" "wait 3"
    import -window root -crop "$size+0+0" +repage "$house/$name-$column-$row.png"; shut
  done; done
  python3 "$make/join.py" "$house" "$name" "$wide" "$high" "$left" "$top" "$seam" "$soft"
  mkdir -p "$house/tiles" "$out/$name"; rm -f "$house"/tiles/*
  python3 "$make/lift.py" "$house/$name.png" "$house/$name.png" "$house/tiles"
  still "$house/$name.png" "$name-nodes" 2600x 50
  for tile in "$house"/tiles/*.png; do avifenc -d 8 -q 46 -s 4 "$tile" "$out/$name/$(basename "$tile" .png).avif" > /dev/null; done
}

if [ "$1" = cards ]; then "$@"; else for stage; do $stage; done; fi
