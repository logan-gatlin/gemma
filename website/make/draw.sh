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
  film fall 210 -1
  still "$house/fall/$(ls "$house/fall" | head -n 1)" fall-first 1600x 60
  magick "$(ls "$house"/fall/*.png | tail -n 1)" -resize 1200x -gravity south -crop 1200x630+0+0 +repage -quality 86 "$out/share.jpg"
  whole fall 45 3450 2363 250 37 0.522 2949 1464 3120x908+3780+1460 1859 3 84 326
}
tide() {
  film tide 240 120
  whole tide 15 3260 2363 360 37 0.697 -2158 1558 5920x1520+160+980 1904 12 736 762
}
film() {
  mkdir -p "$house/$1"
  home "$gemma" export "$make/projects/$1" render-1 image "$house/$1/%04d.png" --frames "$2" --fps 30 --size 1920x1200 --force
  local all=("$house/$1"/*.png)
  encode "$1" 24 34 "scale=1600:1000:flags=lanczos" -framerate 30 -pattern_type glob -i "$house/$1/*.png"
  still "${all[$3]}" "$1" 1600x 60
}
encode() {
  local to=$out/$1 crf=$2 small=$3 filter=$4; shift 4
  ffmpeg -v error -y "$@" -vf "$filter" -c:v libx264 -preset slow -crf "$crf" -pix_fmt yuv420p -movflags +faststart -an "$to.mp4"
  SVT_LOG=1 ffmpeg -v error -y "$@" -vf "$filter" -c:v libsvtav1 -preset 4 -crf "$small" -g 150 -pix_fmt yuv420p -an "$to.webm"
}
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
enter() { hand "to $1 $2 0.3" down up "to $((${size%x*} / 2)) $((${size#*x} + 10)) 0" "wait $3"; }
hand() { printf '%s\n' "$@" | python3 "$make/hand.py" "$DISPLAY" > /dev/null; }
shut() { jobs -p | xargs -r kill 2> /dev/null || true; wait || true; rm -f "$house/display"; unset DISPLAY; }

whole() {
  local name=$1 rest=$2 wide=$3 high=$4 left=$5 top=$6 zoom=$7 x=$8 y=$9 near=${10} seam=${11} soft=${12} free=${13} by=${14}
  for column in 0 1; do for row in 0 1 2; do
    local tops=(600 1150 1800) sides=($((left + 960)) $((left + wide - 960)))
    window "$name" 3840x2400 2 "$(bun -p "JSON.stringify({ view: { zoom: $zoom, center: [$x + (${sides[column]} - 1920) / $zoom, $y + (${tops[row]} - 1200) / $zoom] } })")"
    hand "to 500 340 0" down up "to $free $by 0" "wait $rest" "to $((free + 6)) $by 0.2" "wait 3"
    import -window root -crop "$size+0+0" +repage "$house/$name-$column-$row.png"; shut
  done; done
  python3 "$make/join.py" "$house" "$name" "$wide" "$high" "$left" "$top" "$seam" "$soft"
  still "$house/$name.png" "$name-nodes-large" 50% 48
  still "$house/$name.png" "$name-nodes" 1700x 50
  magick "$house/$name.png" -crop "$near" +repage "$house/near.png"
  still "$house/near.png" "$name-near" x1000 50
  mkdir -p "$house/tiles" "$out/$name"; rm -f "$house"/tiles/*
  magick "$house/$name.png" -crop 1024x1024 -set filename:at '%[fx:page.y/1024]-%[fx:page.x/1024]' +repage "$house/tiles/%[filename:at].png"
  for tile in "$house"/tiles/*.png; do avifenc -d 8 -q 46 -s 4 "$tile" "$out/$name/$(basename "$tile" .png).avif" > /dev/null; done
}
run() {
  window petals 1440x900 1; enter 200 170 8
  record run 25 "" "to 560 860 0.4" "wait 0.6" "to 155 189 1.6" "wait 0.3" down "to 278 80 4.2" "wait 0.5" "to 118 266 4.4" "wait 0.3" "to 155 189 2.2" "wait 0.2" up "wait 0.4" "to 958 740 1.9" "wait 0.2" "down 3" "up 3" "wait 1.2" "to 1055 779 0.5" "wait 0.5" "to 999 837 0.5" "wait 0.5" "to 919 837 0.5" "wait 0.5" "to 861 779 0.5" "wait 2.5"
}
tall() {
  window petals 1080x1950 1.5 "$(cat "$make/tall.json")"; enter 250 255 8
  record tall 26 "crop=1080:1890:0:60," "to 900 1750 0.4" "wait 0.6" "to 147 232 1.6" "wait 0.3" down "to 332 53 4" "wait 0.5" "to 92 483 4.8" "wait 0.3" "to 147 232 2.2" "wait 0.2" up "wait 0.4" "to 810 200 1.9" "wait 0.2" "down 3" "up 3" "wait 1.2" "to 900 300 0.5" "wait 0.5" "to 760 300 0.5" "wait 0.5" "to 720 240 0.5" "wait 2.5"
}
record() {
  local name=$1 crf=$2 cut=$3; shift 3
  ffmpeg -v error -y -f x11grab -draw_mouse 1 -framerate 60 -video_size "$size" -i "$DISPLAY" -t 26 -c:v libx264 -preset ultrafast -qp 4 -pix_fmt yuv444p "$house/$name.mkv" & film=$!
  hand "$@"
  wait $film
  shut
  encode "$name" "$crf" 40 "${cut}setpts=PTS/2,fps=30" -ss 0.4 -i "$house/$name.mkv"
  ffmpeg -v error -y -i "$out/$name.mp4" -frames:v 1 "$house/first.png"
  still "$house/first.png" "$name" 100% 55
}

if [ "$1" = cards ]; then "$@"; else for stage; do $stage; done; fi
