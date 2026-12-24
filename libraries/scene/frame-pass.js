import { input, instruments, light, number, role, string, texture, ui } from "@gemma/core";
import { compute, levelsOf } from "./pass.js";

const initial = `@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let p = vec2i(id.xy);
  if (any(id.xy >= textureDimensions(image))) { return; }
  let c = lightOf(textureLoad(image, p, 0));
  textureStore(field, p, vec4f(brightnessOf(c)));
  textureStore(result, p, pictureOf(vec4f(c.rgb * amount, c.a)));
}`;

const suffix = `
${light.wgsl}
@group(0) @binding(0) var<storage, read> amount: f32;
@group(0) @binding(1) var result: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var field: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var image: texture_2d<f32>;
@group(0) @binding(4) var past: texture_2d<f32>;
@group(0) @binding(5) var motion: texture_2d<f32>;
@group(0) @binding(6) var depth: texture_2d<f32>;
@group(0) @binding(7) var ids: texture_2d<f32>;
@group(0) @binding(8) var mask: texture_2d<f32>;
`;
const more = role("optional", texture()), extras = ["past", "motion", "depth", "ids", "mask"], levels = ["depth", "ids", "mask"];

export default {
  name: "Frame Pass",
  description: "Run WGSL code over a picture, with its past, motion and depth at hand, and a data map beside it",
  tags: ["wgsl", "kernel", "program", "compute", "hdr", "gpu", "temporal"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M2 2h14v14H2zM6 2v14M12 2v14M2 6h14M2 12h14"/>
  </svg>`,
  inputs: { image: texture(), source: input(string(), initial), amount: input(number(), 1), ...Object.fromEntries(extras.map(key => [key, more])) },
  outputs: { result: texture(), field: texture() },
  labels: {
    inputs: { source: "WGSL code", past: "Past image", motion: "Motion map", depth: "Depth map", ids: "Object map" },
    outputs: { field: "Data map" },
  },
  pixels: ["result"],
  execute({ inputs }) {
    const { image, source, amount } = inputs;
    if (!image || amount == null || source == null) return null;
    const { width, height } = image.texture;
    return compute({ width, height, code: source + suffix, buffers: [new Float32Array([amount])],
      images: [image, ...extras.map(key => levels.includes(key) ? levelsOf(inputs[key]) : inputs[key])],
      targets: { result: "rgba16f", field: "r32f" } });
  },
  display(context) {
    const { ports, output } = context;
    return [
      ui.ports(instruments.picturePanel(output("result"), instruments.lacking(ports) ?? "—"), { input: "image", output: "result" }),
      instruments.program(context, "source", { suffix, hint: "Use @compute @workgroup_size(8, 8) fn main" }),
      instruments.scaleField(context, "amount", { width: 264, step: 0.01, pitch: 0.1 }),
      ui.column(extras.map(key => ui.ports(ui.labelValue("", instruments.extent(ports[key].value, levels.includes(key))), { input: key }))),
      ui.ports(ui.labelValue("", instruments.extent(output("field"))), { output: "field" }),
    ];
  },
};
