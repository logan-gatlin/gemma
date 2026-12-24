import { boolean, role, transforms, ui } from "@gemma/core";
import { historyShape, poses } from "./frame.js";
import { frameShape } from "./material.js";
import { reading } from "./rows.js";
import { compute } from "./pass.js";
import { scaleAt } from "./view.js";

const motion = `struct View {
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

function mapToLast(object, old) {
  if (old?.position !== object.position) return Array(16).fill(0);
  const solid = t => transforms.solid(t ?? transforms.identity(3));
  const inverse = transforms.inverse(solid(object.transform));
  if (!inverse) return Array(16).fill(0);
  const t = transforms.join(solid(old.transform), inverse);
  return [...t.x, 0, ...t.y, 0, ...t.z, 0, ...t.origin, 1];
}

export default {
  name: "Frame History",
  description: "Match visible points to the preceding tick and reject hidden or changed geometry",
  tags: ["velocity", "motion", "history", "temporal", "frame", "previous"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M2 8a7 7 0 1 1 1 5M2 3v5h5M9 4v5l4 2"/>
  </svg>`,
  stateful: true,
  pixels: false,
  inputs: { frame: frameShape, reset: role("optional", boolean()) },
  labels: { inputs: { frame: "Raw frame" } },
  outputs: { history: historyShape },
  execute({ inputs: { frame, reset }, connected, previous }) {
    if (!frame || (connected.includes("reset") && reset == null)) return null;
    const { width, height } = frame.color.texture, now = poses.get(frame.color);
    if (!now) throw Error("Frame History needs camera and object data from Render.");
    const before = previous?.inputs.frame, last = before && poses.get(before.color);
    const reuse = !!(last && !reset && before.color.texture.width === width && before.color.texture.height === height &&
      now.camera.lens === last.camera.lens && now.camera.forward.reduce((n, v, i) => n + v * last.camera.forward[i], 0) > 0);
    const prior = reuse ? before : frame, old = reuse ? last : now;
    const { camera, objects } = now;
    const scaled = (axis, i) => axis.map(n => n * camera.frame[i] / scaleAt(camera, 1));
    const data = new Float32Array([...old.camera.matrix, ...old.camera.eye, Number(reuse), ...old.camera.forward, Number(camera.angle > 0),
      ...camera.eye, 0, ...camera.forward, 0, ...scaled(camera.right, 0), 0, ...scaled(camera.up, 1), 0,
      ...(objects.length ? objects.flatMap((o, i) => mapToLast(o, old.objects[i])) : Array(16).fill(0))]);
    const result = compute({ width, height, code: motion, buffers: [data], targets: { motion: "rgba16f" },
      images: [frame.depth, frame.ids, prior.depth, prior.ids] });
    return { history: { previous: prior, motion: result.motion } };
  },
  display({ ports }) {
    const size = ports.frame.value?.color.texture;
    return [
      ui.ports(reading(size ? size.width + " × " + size.height : "—", !!size), { input: "frame", output: "history" }),
      ui.ports(reading(ports.reset.value === null || !ports.reset.connected ? "—" : ports.reset.value ? "On" : "Off", !!ports.reset.value), { input: "reset" }),
    ];
  },
};
