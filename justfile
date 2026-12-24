set positional-arguments

burst := if `command -v burst || true` == "" { "" } else { "burst --" }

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
      find Cargo.toml Cargo.lock build.rs src assets bundle -type f \
        \( ! -name '*.js' -o -name imports.js \) -exec cksum {} + | LC_ALL=C sort
    )
    if [[ -x "$dir/gemma" && -f "$dir/stamp" && "$(<"$dir/stamp")" == "$stamp" ]]; then exit 0; fi
    build=(cargo build --locked --profile shot --bin gemma)
    if command -v burst >/dev/null; then
      burst --out target/shot/gemma -- "${build[@]}"
    else
      "${build[@]}"
    fi
    trap 'rm -f "$dir/gemma.$$"' EXIT
    cp target/shot/gemma "$dir/gemma.$$"
    mv "$dir/gemma.$$" "$dir/gemma"
    printf '%s\n' "$stamp" > "$dir/stamp"

run: editor
    @target/editor/gemma

profile *args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma profile "$@"

shot *args:
    #!/usr/bin/env bash
    set -e
    shoot=(cargo run --quiet --locked --profile shot -- shot "$@")
    if [ -z "{{burst}}" ]; then exec "${shoot[@]}"; fi
    exec burst --remote --out shots -- bash -c '
      mkdir -p shots
      if ! command -v Xvfb || ! ls /usr/share/vulkan/icd.d/lvp_icd*; then
        echo "Installing Xvfb and Mesa on this server" >&2
        apt() { sudo apt-get -o DPkg::Lock::Timeout=120 "$@"; }
        apt update && apt install -y xvfb mesa-vulkan-drivers
      fi >/dev/null 2> >(grep ^Installing >&2)
      exec "$@"' shot "${shoot[@]}"

test:
    #!/usr/bin/env bash
    exec {{burst}} bash -c '
      set -e
      cargo fmt --check
      mkdir -p target
      (cd ui && cat $(grep -o "[a-z]*\.js" order.json)) > target/ui.js
      bunx --bun oxlint@1.99.0 src libraries
      bunx --bun oxlint@1.99.0 --no-ignore target/ui.js
      cargo clippy --locked --all-targets -- -D warnings
      cargo test --locked --all-targets'

export +args: editor
    #!/usr/bin/env bash
    exec target/editor/gemma export "$@"
