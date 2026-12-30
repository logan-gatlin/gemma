import { Button } from "@gemma/motion/transport.ts";
import { all, type Picture } from "@gemma/core";
import { canvas, plate } from "@gemma/ui";
import { extent } from "@gemma/graphics/size.ts";
import { texture, vectors } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { alike, compute, fromRecord, levelsOf } from "@gemma/graphics/pass.ts";
import { finder, width, height } from "./finder.ts";
import { resetRow } from "./panels.ts";
import { type Scene } from "./shapes.ts";
import { shiftsOf } from "./shifts.ts";
import { depthMatrix, scaleAt, viewOf, type View } from "./view.ts";
import { shifting } from "./wgsl.ts";

const code = `struct View {
  last: mat4x4f, previousEye: vec3f, enabled: f32, previousForward: vec3f, perspective: f32,
  eye: vec3f, forward: vec3f, right: vec3f, up: vec3f,
  models: array<Model>,
}
struct Model { back: mat4x4f, shifts: vec4f }
@group(0) @binding(0) var<storage, read> view: View;
@group(0) @binding(1) var motion: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var seenBefore: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var depth: texture_2d<f32>;
@group(0) @binding(4) var ids: texture_2d<f32>;
@group(0) @binding(5) var oldDepth: texture_2d<f32>;
@group(0) @binding(6) var oldIDs: texture_2d<f32>;
@group(0) @binding(7) var shifts: texture_2d<f32>;

fn vectorAt(p: vec2i, size: vec2f) -> vec3f {
  let id = u32(textureLoad(ids, p, 0).x);
  if (view.enabled == 0 || id == 0u || id > arrayLength(&view.models)) { return vec3f(0); }
  let uv = (vec2f(p) + 0.5) / size;
  let z = textureLoad(depth, p, 0).x;
  let span = view.right * (uv.x - 0.5) + view.up * (0.5 - uv.y);
  let world = view.eye + view.forward * z + span * select(1.0, z, view.perspective > 0);
  let model = view.models[id - 1u];
  let shift = select(vec4f(0, 0, 0, 1), textureLoad(shifts, p, 0), model.shifts.x > 0);
  if (shift.w < 0.5) { return vec3f(0); }
  let back = model.back * vec4f(world + shift.xyz, 1.0);
  let clip = view.last * back;
  if (clip.w <= 0 || any(abs(clip.xy) >= vec2f(clip.w))) { return vec3f(0); }
  let old = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
  let pixel = vec2i(old * size);
  let expected = dot(view.previousForward, back.xyz - view.previousEye);
  let error = abs(textureLoad(oldDepth, pixel, 0).x - expected);
  let valid = u32(textureLoad(oldIDs, pixel, 0).x) == id && error <= max(1e-2, expected * 0.01);
  return vec3f((old - uv) * size, select(0.0, 1.0, valid));
}
@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(motion);
  if (any(id.xy >= size)) { return; }
  let found = vectorAt(vec2i(id.xy), vec2f(size));
  textureStore(motion, id.xy, vec4f(found.xy, 0, 0));
  textureStore(seenBefore, id.xy, vec4f(found.z));
}`;

const { dot, plus, times } = vectors, side = 64, wheel = fromRecord(texture(), { width: side, height: side, data: () => Float32Array.from({ length: 2 * side * side }, (_, i) => {
  const [x, y] = [(i >> 1) % side, Math.floor(i / 2 / side)].map(n => 1 - (2 * n + 1) / side);
  return (i % 2 ? y : x) / Math.max(1, Math.hypot(x, y));
}) });
const follows = (a: View, b: View) => !a.angle === !b.angle && dot(a.forward, b.forward) > 0;

type Row = {
  /** The scene that Render drew. */
  scene: Scene | null;
  /** Forgets what was visible before while this is on. */
  reset?: boolean | null;
};

type Result = {
  /** Offset to the previous picture in pixels, with red pointing right and green down. */
  motionMap: Picture | null;
  /** White where the same point was already visible a moment ago, black where it was hidden. */
  seenBefore: Picture | null;
};

export default class MotionMap {
  static meta = {
    name: "Motion Map",
    description: "Find where each visible point was one tick ago, and which points were visible then",
    tags: ["motion", "vector", "velocity", "history", "previous", "reprojection", "temporal", "motion blur"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
      <path d="M2 8a7 7 0 1 1 1 5M2 3v5h5M9 4v5l4 2"/>
    </svg>`,
  };
  private button = new Button();
  reset = false;

  private scenes: (Scene | null)[] = [];

  execute(given: readonly Row[]): Result[] {
    const held = this.button.read() || this.button.down;
    foresee(() => [code, shifting]);
    this.scenes.length = given.length;
    return given.map(({ scene, reset }, i) => {
      const before = this.scenes[i];
      this.scenes[i] = scene;
      if (!scene || reset === null) return { motionMap: null, seenBefore: null };
      return this.motion(scene, reset || held ? null : before);
    });
  }

  private motion(scene: Scene, before?: Scene | null) {
    const { objects, depthMap: depth, objectMap: ids } = scene, camera = viewOf(scene.camera);
    const reuse = !!before && alike(depth, before.depthMap) && follows(camera, viewOf(before.camera)), last = reuse ? before : scene, was = viewOf(last.camera), { width, height } = depth;
    const { models, shifts } = shiftsOf(camera, { width, height }, objects, last.objects);
    const [across, up] = [camera.right, camera.up].map((axis, i) => times(axis, camera.frame[i] / scaleAt(camera, 1)));
    const aside = plus(times(across, camera.shift[0]), times(up, camera.shift[1])), [eye, ahead] = camera.angle ? [camera.eye, plus(camera.forward, aside)] : [plus(camera.eye, aside), camera.forward];
    const data = new Float32Array([...depthMatrix(was, [0, 0, 0], was.near, was.far), ...was.eye, Number(reuse), ...was.forward, Number(camera.angle > 0),
      ...eye, 0, ...ahead, 0, ...across, 0, ...up, 0,
      ...models]);
    return compute({ width, height, code, buffers: [data], targets: { motionMap: "rg32f", seenBefore: "r32f" },
      images: [...[depth, ids, last.depthMap, last.objectMap].map(levelsOf), shifts] });
  }

  display({ scene, reset }: Row) {
    const { outputs, index } = all<MotionMap>(), { motionMap, seenBefore } = outputs[index] ?? {};
    return plate(
      canvas(width, height, p => {
        finder(p, scene && motionMap ? viewOf(scene.camera) : null, undefined, motionMap ?? undefined);
        if (motionMap) p.show(wheel, 9, height - 39, 30, 30, { stroke: "quiet", width: 1 });
      }).ports({ input: "scene", output: "motionMap" }),
      resetRow(width, this.button, reset),
      canvas(width, 64, p => {
        p.rect(0, 0, width, 64, "glass");
        if (!seenBefore) return p.show(null, 0, 0, width, 64);
        p.show(seenBefore, 6, 5, 100, 54);
        p.show(extent(seenBefore), 110, 0, width - 120, 64, { color: "cable", align: "end" });
      }).ports({ output: "seenBefore" }),
    );
  }
}
