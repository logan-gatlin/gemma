import { input, number, role, string, texture, ui } from "@gemma/core";
import { historyShape, poses } from "./frame.js";
import { frameShape } from "./material.js";
import { compute } from "./pass.js";

const initial = `@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let p = vec2i(id.xy);
  if (any(id.xy >= textureDimensions(color))) { return; }
  let c = textureLoad(color, p, 0);
  let light = dot(c.rgb, vec3f(0.2126, 0.7152, 0.0722));
  textureStore(field, p, vec4f(light));
  textureStore(result, p, vec4f(c.rgb * amount, c.a));
}`;

const suffix = `
@group(0) @binding(0) var<storage, read> amount: f32;
@group(0) @binding(1) var result: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var field: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var color: texture_2d<f32>;
@group(0) @binding(4) var depth: texture_2d<f32>;
@group(0) @binding(5) var ids: texture_2d<f32>;
@group(0) @binding(6) var prior: texture_2d<f32>;
@group(0) @binding(7) var motion: texture_2d<f32>;
@group(0) @binding(8) var mask: texture_2d<f32>;
`;

export default {
  name: "Frame Pass",
  description: "Run a WGSL compute kernel over an HDR frame and write a scalar field alongside it",
  tags: ["wgsl", "kernel", "program", "compute", "hdr", "gpu", "temporal"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M2 2h14v14H2zM6 2v14M12 2v14M2 6h14M2 12h14"/>
  </svg>`,
  inputs: { frame: frameShape, source: input(string(), initial), amount: input(number(), 1),
    history: role("optional", historyShape), mask: role("optional", texture({ format: "r32f" })) },
  outputs: { result: frameShape, field: texture({ format: "r32f" }) },
  pixels: false,
  execute({ inputs, connected }) {
    const { frame, source, amount, history, mask } = inputs;
    if (!frame || amount == null || source == null || connected.some(key => inputs[key] == null)) return null;
    const { width, height } = frame.color.texture;
    if (history && (history.motion.texture.width !== width || history.motion.texture.height !== height))
      throw Error("History must match the frame size");
    const { result: color, field } = compute({ width, height, code: source + suffix, buffers: [new Float32Array([amount])],
      images: [frame.color, frame.depth, frame.ids, history?.previous.color ?? frame.color, history?.motion ?? frame.ids, mask ?? frame.ids],
      targets: { result: "rgba16f", field: "r32f" } });
    if (poses.has(frame.color)) poses.set(color, poses.get(frame.color));
    return { result: { ...frame, color }, field };
  },
  display({ ports }) {
    const size = ports.frame.value?.color.texture;
    return [
      ui.ports(ui.labelValue("Frame", size ? size.width + " × " + size.height : "—"), { input: "frame", output: "result" }),
      ui.ports(ports.source.connected ? ui.labelValue("WGSL", "Wired") : ui.textEditor("source", {
        label: "WGSL", language: "wgsl", validation: { suffix, hint: "Use @compute @workgroup_size(8, 8) fn main" },
      }), { input: "source" }),
      ui.number("amount", { label: "Amount", step: 0.01 }),
      ui.ports(ui.labelValue("History", ports.history.value ? "Previous" : "Current"), { input: "history" }),
      ui.ports(ui.labelValue("Mask", ports.mask.value ? "Field" : "Object IDs"), { input: "mask" }),
      ui.ports(ui.labelValue("Field", "r32f"), { output: "field" }),
    ];
  },
};
