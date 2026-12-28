set positional-arguments

burst := if `command -v burst || true` == "" { "" } else { "burst --remote --" }

[private]
default:
    @just --list

[private]
editor:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ ! -f target/types/tsconfig.json || -n $(find libraries package.json release/types.js -name node_modules -prune -o -newer target/types/tsconfig.json -print -quit) ]]; then
      bun release/types.js . target/types || echo "Other code editors will not know the newest libraries" >&2
    fi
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

profile *args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma profile "$@"

shot *args:
    #!/usr/bin/env bash
    set -e
    shoot=(bash -c 'cargo b --quiet --locked --bin gemma-film; exec cargo run --quiet --locked --bin gemma -- shot "$@"' shot "$@")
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
    render='bash ui/join.sh; cargo b --quiet --locked --bin gemma-film; exec cargo run --quiet --locked --bin gemma -- demos "$@"'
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
      bunx --bun oxlint@1.99.0 src page libraries release website docs
      bunx --bun tsc -p libraries --declaration
      bunx --bun tsc -p ui
      bunx --bun tsc -p src
      bunx --bun tsc -p page
      bunx --bun tsc -p website
      bunx --bun tsc -p release
      bunx --bun oxlint@1.99.0 --no-ignore target/ui.ts
      cargo clippy --locked --all-targets -- -D warnings
      bash website/make/engine.sh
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
    {{ if burst == "" { "" } else { "burst --remote --out target/website-engine --" } }} bash website/make/engine.sh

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
