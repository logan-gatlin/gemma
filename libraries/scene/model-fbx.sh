set -eu
mkdir -p target/ufbx
for file in ufbx.h ufbx.c; do
  curl -fsSL "https://raw.githubusercontent.com/ufbx/ufbx/v0.21.3/$file" -o "target/ufbx/$file"
done
sha256sum --check <<'SUMS'
1f2a99608749e4d5d57fb924c79dbd9190a4c3c89c55219e436d20427da46fb4  target/ufbx/ufbx.h
b06f17dc6ddfa8174903749151182a07b2666cc09e2e43af59363ddd2432e03a  target/ufbx/ufbx.c
SUMS
uv run --no-project --with ziglang==0.14.1 python -m ziglang cc -target wasm32-wasi -mexec-model=reactor -Os -flto -fvisibility=hidden -Wl,--strip-all -Wl,--max-memory=536870912 \
  -DUFBX_NO_STDIO -DUFBX_REAL_IS_FLOAT -DUFBX_NO_SUBDIVISION -DUFBX_NO_TESSELLATION -DUFBX_NO_OBJ -DUFBX_NO_GEOMETRY_CACHE \
  -Itarget/ufbx libraries/scene/model-fbx.c target/ufbx/ufbx.c -o libraries/scene/model-fbx.wasm
