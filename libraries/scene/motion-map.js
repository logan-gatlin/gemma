import { boolean, createTexture, input, instruments, mediaError, output, texture, transforms, ui, vectors } from "@gemma/core";
import { alike, compute, levelsOf } from "@gemma/graphics/pass.js";
import { finder } from "./panels.js";
import { listOf, thingsShape } from "./shapes.js";
import { cameraShape, mapFits, scaleAt } from "./view.js";

const code = `struct View {
  last: mat4x4f, previousEye: vec3f, enabled: f32, previousForward: vec3f, perspective: f32,
  eye: vec3f, forward: vec3f, right: vec3f, up: vec3f,
  models: array<mat4x4f>,
}
@group(0) @binding(0) var<storage, read> view: View;
@group(0) @binding(1) var motion: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var seenBefore: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var depth: texture_2d<f32>;
@group(0) @binding(4) var ids: texture_2d<f32>;
@group(0) @binding(5) var oldDepth: texture_2d<f32>;
@group(0) @binding(6) var oldIDs: texture_2d<f32>;

fn vectorAt(p: vec2i, size: vec2f) -> vec3f {
  let id = u32(textureLoad(ids, p, 0).x);
  if (view.enabled == 0 || id == 0u || id > arrayLength(&view.models)) { return vec3f(0); }
  let uv = (vec2f(p) + 0.5) / size;
  let z = textureLoad(depth, p, 0).x;
  let span = view.right * (uv.x - 0.5) + view.up * (0.5 - uv.y);
  let world = view.eye + view.forward * z + span * select(1.0, z, view.perspective > 0);
  let back = view.models[id - 1u] * vec4f(world, 1.0);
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

const size = { width: 266, height: 154 };
const side = 64, wheel = createTexture({ width: side, height: side, format: "rg32f" }, () => Float32Array.from({ length: 2 * side * side }, (_, i) => {
  const [x, y] = [(i >> 1) % side, Math.floor(i / 2 / side)].map(n => 1 - (2 * n + 1) / side);
  return (i % 2 ? y : x) / Math.max(1, Math.hypot(x, y));
}));
const zero = Array(16).fill(0);
function mapToLast(object, old) {
  if (!object || !old || (old.geometry ?? old) !== (object.geometry ?? object)) return zero;
  const solid = t => transforms.solid(t ?? transforms.identity(3));
  const inverse = transforms.inverse(solid(object.placement));
  return inverse ? transforms.matrix(transforms.join(solid(old.placement), inverse)) : zero;
}

const known = ({ camera, objects, depthMap, objectMap }) => !!(camera && objects && depthMap && objectMap);
const follows = (a, b) => a.lens === b.lens && vectors.dot(a.forward, b.forward) > 0;

export default {
  name: "Motion Map",
  description: "Find where each visible point was one tick ago, and which points were visible then",
  tags: ["velocity", "motion", "vector", "history", "temporal", "previous", "reprojection", "motion blur"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M2 8a7 7 0 1 1 1 5M2 3v5h5M9 4v5l4 2"/>
  </svg>`,
  remembers: true,
  everyTick: true,
  shows: ["motionMap"],
  inputs: {
    camera: input(cameraShape, null, "The camera to look through."),
    objects: input(thingsShape, null, "The objects in the picture."),
    depthMap: input(texture(), null, "The depth map that Render made with the same camera and objects."),
    objectMap: input(texture(), null, "The object map that Render made with the same camera and objects."),
    reset: input(boolean(), null, "Forgets what was visible before while this is on.", { role: "optional" }),
  },
  outputs: {
    motionMap: output(texture(), "How far and which way each pixel moved."),
    seenBefore: output(texture(), "White where the same point was already visible a moment ago, black where it was hidden."),
  },
  execute({ inputs, connected, previous, changed, rest }) {
    const { camera, objects, depthMap: depth, objectMap: ids, reset } = inputs;
    if (previous && !Object.keys(inputs).some(changed)) rest();
    if (!known(inputs) || connected.includes("reset") && reset == null) return null;
    if (!mapFits(camera, depth.texture) || !alike(depth, ids)) throw "Both maps must be drawn through this camera, in one size";
    const before = previous?.inputs, reuse = !!before && known(before) && !reset && alike(depth, before.depthMap) && follows(camera, before.camera);
    const last = reuse ? before : inputs, things = listOf(objects), old = listOf(last.objects);
    const [across, down] = [camera.right, camera.up].map((axis, i) => vectors.times(axis, camera.frame[i] / scaleAt(camera, 1)));
    const data = new Float32Array([...last.camera.matrix, ...last.camera.eye, Number(reuse), ...last.camera.forward, Number(camera.angle > 0),
      ...camera.eye, 0, ...camera.forward, 0, ...across, 0, ...down, 0,
      ...(things.length ? things.flatMap((thing, i) => mapToLast(thing, old[i])) : zero)]);
    const { width, height } = depth.texture;
    return compute({ width, height, code, buffers: [data], targets: { motionMap: "rg32f", seenBefore: "r32f" },
      images: [depth, ids, last.depthMap, last.objectMap].map(levelsOf) });
  },
  display({ ports, outputs, error }) {
    const map = key => ui.ports(ui.readout(instruments.extent(ports[key].value, true)), { input: key });
    const motion = outputs.motionMap, fault = motion ? mediaError(motion) : error;
    const screen = fault || !motion ? instruments.picturePanel(motion, { fault })
      : ui.fixed(size.width, size.height, instruments.face(size.width, size.height, p => {
        finder(p, ports.camera.value, { ...size, under: view => p.picture(motion, view.left, view.top, view.w, view.h) });
        p.picture(wheel, 9, size.height - 39, 30, 30);
        p.draw.rect(8.5, size.height - 39.5, 31, 31, { radius: 1, stroke: instruments.low, strokeWidth: 1 });
      }));
    return [
      instruments.mount(screen, { camera: 77 - instruments.jack / 2, objects: 77 + instruments.jack / 2 }, { motionMap: 77 }),
      ui.column([map("depthMap"), map("objectMap"), ui.readout({ input: "reset" }),
        ui.ports(ui.readout(instruments.extent(outputs.seenBefore)), { output: "seenBefore" })]),
    ];
  },
};
