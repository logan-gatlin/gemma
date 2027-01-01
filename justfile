set positional-arguments

burst := if `command -v burst || true` == "" { "" } else { "burst --remote --" }

[private]
default:
    @just --list

[private]
editor:
    #!/usr/bin/env bash
    set -euo pipefail
    dir=target/editor
    mkdir -p "$dir"
    stamp=$(
      printf '%s\n' "$PWD" "$(uname -sm)"
      find Cargo.toml Cargo.lock build.rs page/keys.json forks src assets bundle docs film/Cargo.toml film/src film/length live/Cargo.toml live/src shared sound start -type f \
        ! -name '*.[jt]s' -exec cksum {} + | LC_ALL=C sort
    )
    if [[ -x "$dir/gemma" && -f "$dir/stamp" && "$(<"$dir/stamp")" == "$stamp" ]]; then exit 0; fi
    build='export CARGO_PROFILE_DEV_OPT_LEVEL=1
      helper() { cargo build --locked --bin "gemma-$1" || { echo "$2 will not work: $1/ could not be built" >&2; : > "target/debug/gemma-$1"; }; }
      cargo build --locked --bin gemma && helper film Video && helper live "Video Input" && helper start "Exporting a project as a program"'
    rm -f target/debug/gemma-film target/debug/gemma-live target/debug/gemma-start
    if command -v burst >/dev/null; then
      burst --remote --out target/debug/gemma --out target/debug/gemma-engine --out target/debug/gemma-film --out target/debug/gemma-live --out target/debug/gemma-start -- bash -c "$build"
    else
      bash -c "$build"
    fi
    mv target/debug/gemma "$dir/gemma"
    cmp -s target/debug/gemma-engine "$dir/gemma-engine" || cp -f target/debug/gemma-engine "$dir/gemma-engine"
    for helper in gemma-film gemma-live gemma-start; do
      rm -f "$dir/$helper"
      if [[ -s target/debug/$helper ]]; then mv "target/debug/$helper" "$dir/$helper"; fi
    done
    printf '%s\n' "$stamp" > "$dir/stamp"
    "$dir/gemma" kinds || true

run: editor
    #!/usr/bin/env bash
    alone=(systemd-run --user --scope --quiet --slice=app.slice)
    if "${alone[@]}" true 2>/dev/null; then exec "${alone[@]}" target/editor/gemma; fi
    exec target/editor/gemma

slow *args:
    #!/usr/bin/env bash
    exec target/editor/gemma slow "$@"

profile *args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma profile "$@"

[private]
feel-projects:
    #!/usr/bin/env bash
    set -euo pipefail
    projects=${GEMMA_FEEL:-$HOME/.local/share/gemma-feel}
    mkdir -p target/feel/projects
    if [ -d "$projects" ]; then cp -ru "$projects/." target/feel/projects/; fi

[private]
feel-slow entry:
    rm -rf "target/feel/projects/slow-$1"
    just slow "$1" --json --to "target/feel/projects/slow-$1" > "target/feel/projects/slow-$1.json"

feel *args: feel-projects
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "${1:-}" = --slow ]; then just feel-slow "$2"; fi
    words=()
    while [ $# -gt 0 ]; do
      words+=("$1")
      if [ "$1" = --against ]; then
        before=$(bash feel/build.sh "$2")
        mapfile -t -O "${#words[@]}" words <<< "$before"
        shift
      fi
      shift
    done
    now=$(bash feel/build.sh)
    mapfile -t gemma <<< "$now"
    out=${GEMMA_FEEL_OUT:-target/feel/seen}
    use=(bash feel/run.sh --gemma "${gemma[@]}" --projects target/feel/projects --out "$out" "${words[@]}")
    if [ -n "{{burst}}" ]; then use=(burst --remote --out "$out" -- "${use[@]}"); fi
    exec "${use[@]}"

feel-build against="": feel-projects
    #!/usr/bin/env bash
    set -euo pipefail
    bash feel/build.sh > target/feel/now
    rm -f target/feel/before
    if [ -n "$1" ]; then bash feel/build.sh "$1" > target/feel/before; fi
    {{burst}} bash -c 'CARGO_PROFILE_DEV_OPT_LEVEL=1 cargo build --quiet --locked -p gemma-feel'
    cp target/debug/gemma-feel target/feel/gemma-feel

feel-here *parts:
    #!/usr/bin/env bash
    set -euo pipefail
    on=(${GEMMA_FEEL_ON:-})
    feel=(target/feel/gemma-feel --projects target/feel/projects --out target/feel/here)
    sides=(now)
    if [ -s target/feel/before ]; then sides+=(before); fi
    use() {
      mapfile -t gemma < "target/feel/$1"
      if [ "$1" = before ]; then gemma+=(--before); fi
      "${on[@]}" "${feel[@]}" --gemma "${gemma[@]}" "${@:2}"
    }
    if [ $# = 0 ]; then rm -rf target/feel/here; fi
    for side in "${sides[@]}"; do use "$side" --install; done
    if [ $# = 0 ]; then set -- $(seq "$("${feel[@]}" --parts)"); fi
    for part; do
      case $part in
        slow-*) just feel-slow "${part#slow-}"; what=(--slow "${part#slow-}") ;;
        *[!0-9]*) what=("$part") ;;
        *) what=(--part "$part") ;;
      esac
      for side in "${sides[@]}"; do use "$side" "${what[@]}" || true; done
    done
    exec "${feel[@]}" --join

shot *args:
    #!/usr/bin/env bash
    set -e
    shoot=(bash -c 'set -e; bun reader/prepare.ts; cargo b --quiet --locked --bin gemma-film; exec cargo run --quiet --locked --bin gemma -- shot "$@"' shot "$@")
    if [ -z "{{burst}}" ]; then exec "${shoot[@]}"; fi
    out=shots before=
    for arg; do
      case $before in --out) out=$arg ;; esac
      case $arg in --out=*) out=${arg#--out=} ;; esac
      before=$arg
    done
    exec burst --remote --out "$out" -- bash -c '
      mkdir -p "$1"
      shift
      bash src/shot/screen.sh
      exec "$@"' shot "$out" "${shoot[@]}"

demos *args:
    #!/usr/bin/env bash
    set -euo pipefail
    render='set -e; bun reader/prepare.ts; bash ui/join.sh; cargo b --quiet --locked --bin gemma-film; exec cargo run --quiet --locked --bin gemma -- demos "$@"'
    exec {{ if burst == "" { "" } else { "burst --remote --" } }} bash -c "$render" demos "$@" 2> >(grep -v ^Warning: >&2)

test:
    #!/usr/bin/env bash
    set -e
    bun -e '
      const missing = new Set();
      for (const file of ["package.json", ...new Bun.Glob("libraries/*/package.json").scanSync()]) {
        const { dependencies, optionalDependencies, devDependencies } = await Bun.file(file).json();
        for (const name in { ...dependencies, ...optionalDependencies, ...devDependencies })
          if (!await Bun.file(file.replace("package.json", `node_modules/${name}/package.json`)).exists()) missing.add(name);
      }
      if (missing.size) console.error(`Packages are missing here: ${[...missing].join(", ")}. Run "bun install --frozen-lockfile".`), process.exit(1);'
    if find libraries ui src page website/site website/service website/inline -name node_modules -prune -o -name '*.js' -print | grep .; then echo "These have to be TypeScript" >&2; exit 1; fi
    exec {{burst}} bash -c '
      set -e
      cargo fmt --all --check
      bash ui/join.sh
      bunx --bun oxlint@1.99.0 src reader page libraries release website docs
      bunx --bun tsc -p reader
      bun test reader
      bunx --bun tsc -p libraries --declaration
      bunx --bun tsc -p ui
      bunx --bun tsc -p src
      bunx --bun tsc -p page
      bunx --bun tsc -p website
      bunx --bun tsc -p release
      bunx --bun oxlint@1.99.0 --no-ignore target/ui.ts
      cargo clippy --locked --all-targets -- -D warnings
      bash website/make/engine.sh
      bun test website/make/verify.test.js
      {{ if burst == "" { "" } else { "bash src/shot/screen.sh" } }}
      bun docs/check.js
      cargo test --locked --all-targets'

docs: website-engine
    bun docs/check.js

export +args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma export "$@"

page +args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma page "$@"

play +args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma play "$@"

lend *args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma lend "$@"

release:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -n $(git status --porcelain) ]]; then echo "Commit first: a release is made from a commit" >&2; exit 1; fi
    commit=$(git rev-parse HEAD)
    build=(bun release/build.js "$(git log -1 --format=%ct "$commit")")
    if command -v burst >/dev/null; then build=(burst --remote --out target/shipped -- "${build[@]}"); fi
    "${build[@]}"
    echo "$commit" > target/shipped/commit
    bun release/sign.js

elsewhere commit="HEAD":
    @bash release/elsewhere.sh "$1"

installed:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf target/installed
    archive=target/shipped/$(bun -e 'import { archive } from "./release/version.js"; console.log(archive)')
    exec {{ if burst == "" { "" } else { "burst --remote --out target/installed --" } }} bash release/installed.sh "$archive" target/installed

publish:
    #!/usr/bin/env bash
    exec bun release/publish.js

website port="8318":
    @exec bun --watch --no-clear-screen website/make/serve.js {{port}}

website-engine:
    {{ if burst == "" { "" } else { "burst --remote --out target/website-engine --out target/signatures.json --" } }} bash website/make/engine.sh

website-build: website-engine website-cards
    GEMMA_OUT=target/website-online bun website/make/build.js whole

website-cards *nodes:
    #!/usr/bin/env bash
    set -euo pipefail
    wanted=$(bun website/make/cards.js wanted "$@")
    if [ -z "$wanted" ]; then echo "Every card is up to date"; exit; fi
    echo "Drawing $(wc -w <<< "$wanted") cards"
    out=target/website-drawn
    {{ if burst == "" { "" } else { "burst --remote --out target/website-drawn --" } }} bash website/make/draw.sh $out cards $wanted
    bun website/make/cards.js keep $out
    rm -rf $out

website-art *stages="fall tide chapters":
    #!/usr/bin/env bash
    set -euo pipefail
    out=target/website-drawn
    {{ if burst == "" { "" } else { "burst --remote --out target/website-drawn --" } }} bash website/make/draw.sh $out {{stages}}
    cp -r $out/* website/site/art/
    rm -rf $out
