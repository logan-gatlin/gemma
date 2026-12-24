import { boolean, instruments, mediaError, role, texture, transforms, ui } from "@gemma/core";
import { compute, levelsOf } from "@gemma/graphics/pass.js";
import { finder } from "./panels.js";
import { thingsShape } from "./shapes.js";
import { cameraShape, mapFits, scaleAt } from "./view.js";

const code = `struct View {
  last: mat4x4f, previousEye: vec3f, enabled: f32, previousForward: vec3f, perspective: f32,
  eye: vec3f, forward: vec3f, right: vec3f, up: vec3f,
  models: array<mat4x4f>,
}
@group(0) @binding(0) var<storage, read> view: View;
@group(0) @binding(1) var motion: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var depth: texture_2d<f32>;
@group(0) @binding(3) var ids: texture_2d<f32>;
@group(0) @binding(4) var oldDepth: texture_2d<f32>;
@group(0) @binding(5) var oldIDs: texture_2d<f32>;

fn vectorAt(p: vec2i, size: vec2f) -> vec4f {
  let id = u32(textureLoad(ids, p, 0).x);
  if (view.enabled == 0 || id == 0u || id > arrayLength(&view.models)) { return vec4f(0, 0, 0, 1); }
  let uv = (vec2f(p) + 0.5) / size;
  let z = textureLoad(depth, p, 0).x;
  let span = view.right * (uv.x - 0.5) + view.up * (0.5 - uv.y);
  let world = view.eye + view.forward * z + span * select(1.0, z, view.perspective > 0);
  let back = view.models[id - 1u] * vec4f(world, 1.0);
  let clip = view.last * back;
  if (clip.w <= 0 || any(abs(clip.xy) >= vec2f(clip.w))) { return vec4f(0, 0, 0, 1); }
  let old = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
  let pixel = vec2i(old * size);
  let expected = dot(view.previousForward, back.xyz - view.previousEye);
  let error = abs(textureLoad(oldDepth, pixel, 0).x - expected);
  let valid = u32(textureLoad(oldIDs, pixel, 0).x) == id && error <= max(1e-4, expected * 0.01);
  return vec4f((old - uv) * size, select(0.0, 1.0, valid), 1);
}
@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(motion);
  if (any(id.xy >= size)) { return; }
  textureStore(motion, id.xy, vectorAt(vec2i(id.xy), vec2f(size)));
}`;

const size = { width: 266, height: 154 };
const zero = Array(16).fill(0), listOf = value => Array.isArray(value) ? value : [value];
function mapToLast(object, old) {
  if (!old || (old.geometry ?? old) !== (object.geometry ?? object)) return zero;
  const solid = t => transforms.solid(t ?? transforms.identity(3));
  const inverse = transforms.inverse(solid(object.placement));
  return inverse ? transforms.matrix(transforms.join(solid(old.placement), inverse)) : zero;
}

const known = ({ camera, mesh, depth, ids }) => !!(camera && mesh && depth && ids);
const alike = (a, b) => a.texture.width === b.texture.width && a.texture.height === b.texture.height;
const follows = (a, b) => a.lens === b.lens && a.forward.reduce((sum, n, i) => sum + n * b.forward[i], 0) > 0;

export default {
  name: "Motion Map",
  description: "Find where each visible point was one tick ago. Red and green count pixels, blue is 0 where the point was hidden or its mesh is new",
  tags: ["velocity", "motion", "vector", "history", "temporal", "previous", "reprojection", "motion blur"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M2 8a7 7 0 1 1 1 5M2 3v5h5M9 4v5l4 2"/>
  </svg>`,
  stateful: true,
  pixels: ["motion"],
  inputs: { camera: cameraShape, mesh: thingsShape, depth: texture(), ids: texture(), reset: role("optional", boolean()) },
  labels: { inputs: { depth: "Depth map", ids: "Object map" }, outputs: { motion: "Motion map" } },
  outputs: { motion: texture() },
  execute({ inputs, connected, previous, changed, rest }) {
    const { camera, mesh, depth, ids, reset } = inputs;
    if (previous && !Object.keys(inputs).some(changed)) rest();
    if (!known(inputs) || connected.includes("reset") && reset == null) return null;
    if (!mapFits(camera, depth.texture) || !alike(depth, ids)) throw "Both maps must be drawn through this camera, in one size.";
    const before = previous?.inputs, reuse = !!before && known(before) && !reset && alike(depth, before.depth) && follows(camera, before.camera);
    const last = reuse ? before : inputs, things = listOf(mesh), old = listOf(last.mesh);
    const scaled = (axis, i) => axis.map(n => n * camera.frame[i] / scaleAt(camera, 1));
    const data = new Float32Array([...last.camera.matrix, ...last.camera.eye, Number(reuse), ...last.camera.forward, Number(camera.angle > 0),
      ...camera.eye, 0, ...camera.forward, 0, ...scaled(camera.right, 0), 0, ...scaled(camera.up, 1), 0,
      ...(things.length ? things.flatMap((thing, i) => mapToLast(thing, old[i])) : zero)]);
    const { width, height } = depth.texture;
    return compute({ width, height, code, buffers: [data], targets: { motion: "rgba16f" },
      images: [depth, ids, last.depth, last.ids].map(levelsOf) });
  },
  display({ ports, output, error }) {
    const map = key => ui.ports(ui.labelValue("", instruments.extent(ports[key].value, true)), { input: key });
    const { connected, value } = ports.reset, motion = output("motion"), fault = motion ? mediaError(motion) : error;
    const screen = fault || !motion ? instruments.picturePanel(motion, instruments.lacking(ports) ?? "—", { fault })
      : ui.fixed(size.width, size.height, instruments.face(size.width, size.height, p =>
        finder(p, ports.camera.value, { ...size, under: view => p.picture(motion, view.left, view.top, view.w, view.h) })));
    return [
      instruments.mount(screen, { camera: 55, mesh: 99 }, { motion: 77 }),
      ui.column([map("depth"), map("ids"), ui.ports(ui.labelValue("", connected && value !== null ? value ? "On" : "Off" : null), { input: "reset" })]),
    ];
  },
};
