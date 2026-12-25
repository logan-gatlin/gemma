set -euo pipefail
out=$PWD/$1 make=$PWD/website/make; shift
rm -rf "$out"; mkdir -p "$out"
export CARGO_PROFILE_DEV_OPT_LEVEL=1
cargo build --quiet --locked --bin gemma
cargo build --quiet --locked -p gemma-film
gemma=$PWD/target/debug/gemma
house=$(mktemp -d)
mkdir -p "$house"/{run,cache,Documents/Gemma/Projects}; chmod 700 "$house/run"
trap 'jobs -p | xargs -r kill 2>/dev/null; rm -rf "$house"' EXIT
home() { env -i PATH="$PATH" HOME="$house" XDG_RUNTIME_DIR="$house/run" XDG_CACHE_HOME="$house/cache" LANG=C.UTF-8 ALSA_CONFIG_PATH=/dev/null ${DISPLAY:+DISPLAY="$DISPLAY"} "$@"; }

cards() {
  home "$gemma" kinds
  mkdir -p "$house/shots"
  for _ in 1 2 3 4; do
    bun "$make/cards.js" shots "$house/shots" "$@" | while read -r line; do "$gemma" shot $line --out "$house/shots" < /dev/null | grep -v '  [0-9]*x[0-9]*$' || true; done
  done
  python3 "$make/cut.py" "$house/shots" "$out" "$@" > "$house/sizes.json"
  bun "$make/cards.js" facts "$(ls -t "$house"/cache/gemma/nodes/*.json | head -n 1)" "$house/sizes.json" > "$out/facts.json"
}

films() {
  film fall 210 -1
  still "$house/fall/$(ls "$house/fall" | head -n 1)" fall-first 1600x 60
  magick "$(ls "$house"/fall/*.png | tail -n 1)" -resize 1200x -gravity south -crop 1200x630+0+0 +repage -quality 86 "$out/share.jpg"
  film tide 240 120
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
  Xvfb -displayfd 3 -nolisten tcp -dpi 96 -screen 0 "$2x24" 3> "$house/display" 2> /dev/null &
  until [ -s "$house/display" ]; do sleep 0.1; done
  DISPLAY=:$(cat "$house/display"); export DISPLAY
  home GPUI_X11_SCALE_FACTOR=1 "$gemma" > "$house/$1.log" 2>&1 &
  until xdotool search --onlyvisible --name . windowmove 0 0 windowsize ${2/x/ } > /dev/null 2>&1; do sleep 0.2; done
  sleep 3
  hand "to $4 250 0.3" down up "wait $3" "to $((${2%x*} - 60)) $((${2#*x} / 8)) 0.5" "wait 2" down "wait 1" up "wait 5"
}
hand() { printf '%s\n' "$@" | python3 "$make/hand.py" "$DISPLAY" > /dev/null; }
shut() { jobs -p | xargs -r kill 2> /dev/null || true; wait || true; rm -f "$house/display"; unset DISPLAY; }

windows() {
  window fall 3840x2400 45 1200; cards_of fall 3450x2363+250+37
  window tide 3840x2400 15 1200; cards_of tide 3260x2363+360+37
}
cards_of() {
  import -window root -crop "$2" +repage "$house/$1.png"; shut
  still "$house/$1.png" "$1-cards-large" 100% 48
  still "$house/$1.png" "$1-cards" 1700x 50
}
run() {
  window petals 1440x900 8 200
  ffmpeg -v error -y -f x11grab -draw_mouse 1 -framerate 60 -video_size 1440x900 -i "$DISPLAY" -t 26 -c:v libx264 -preset ultrafast -qp 4 -pix_fmt yuv444p "$house/run.mkv" & film=$!
  hand "to 560 860 0.4" "wait 0.6" "to 177 189 1.6" "wait 0.3" down "to 300 80 4.2" "wait 0.5" "to 140 266 4.4" "wait 0.3" "to 177 189 2.2" "wait 0.2" up "wait 0.4" "to 958 520 1.9" "wait 0.2" "down 3" "up 3" "wait 1.2" "to 1055 559 0.5" "wait 0.5" "to 999 617 0.5" "wait 0.5" "to 919 617 0.5" "wait 0.5" "to 861 559 0.5" "wait 2.5"
  wait $film
  shut
  encode run 25 40 "setpts=PTS/2,fps=30" -ss 0.4 -i "$house/run.mkv"
  ffmpeg -v error -y -i "$out/run.mp4" -frames:v 1 "$house/first.png"
  still "$house/first.png" run 100% 55
}

if [ "$1" = cards ]; then "$@"; else for stage; do $stage; done; fi
