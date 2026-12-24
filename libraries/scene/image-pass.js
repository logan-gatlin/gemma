import { input, instruments, number, role, string, texture, ui, vector } from "@gemma/core";
import { levelsOf, pass, passSuffix } from "./pass.js";

const initial = `var<private> gain: f32 = 1.0; // @input

fn draw(at: vec2f) -> vec4f {
  let uv = at / settings.size;
  let c = textureSampleLevel(image0, smoothly, uv, 0.0);
  return vec4f(c.rgb * gain, c.a);
}`;
const validation = { suffix: passSuffix({ size: [1, 1] }, 1), hint: "Expected fn draw(at: vec2f) -> vec4f" };

function parameters(source) {
  const fields = [];
  let binding = 3;
  for (const line of source.split("\n")) {
    const extra = /^\s*@group\(0\)\s*@binding\((\d+)\)\s+var\s+([A-Za-z_]\w*)\s*:\s*texture_2d<f32>\s*;\s*\/\/\s*@(image|depth)\s*$/.exec(line);
    if (extra) {
      const [, index, name, type] = extra;
      if (+index !== binding) throw "Expected texture binding " + binding + " for " + name;
      binding++;
      fields.push({ name, type, image: true, shape: texture() });
      continue;
    }
    if (!/\/\/\s*@input\s*$/.test(line)) continue;
    const match = /^\s*var\s*<\s*private\s*>\s+([A-Za-z_]\w*)\s*:\s*(f32|vec[234]f)\s*(?:=([^;]*))?;\s*\/\//.exec(line);
    if (!match) throw "Mark a private f32 or vector declaration with // @input";
    const [, name, type, initial] = match;
    fields.push({ name, type, initial: initial?.trim() || "0", shape: type === "f32" ? number() : vector(Number(type[3])) });
  }
  const used = new Set();
  for (const { name } of fields) {
    if (["image", "source", "result", "size", "settings", "deep", "__proto__"].includes(name) || used.has(name))
      throw "Choose another input name for " + name;
    used.add(name);
  }
  return fields;
}

export default {
  name: "Image Pass",
  description: "Run WGSL over a picture. Mark a private number or vector with // @input to wire it.",
  tags: ["gpu", "shader", "post", "effect", "wgsl", "texture", "filter"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="1.5" y="3" width="15" height="12" rx="2"/><path d="m4 12 3-4 3 3 2-2 2 3M9 3v12"/>
  </svg>`,
  config: { source: initial, deep: false },
  inputs({ config }) {
    const values = parameters(config.source).map(({ name, shape, image }) => [name, image ? shape : role("override", shape)]);
    return { image: texture(), source: input(string(), config.source), ...Object.fromEntries(values) };
  },
  outputs: { result: texture() },
  labels: { inputs: { source: "WGSL code" } },
  pixels: ["result"],
  execute({ config, inputs, connected }) {
    const { image, source } = inputs;
    if (source == null) return null;
    if (connected.includes("source")) {
      const names = text => parameters(text).map(({ name, type }) => name + ":" + type).sort().join();
      if (names(source) !== names(config.source)) throw Error("Wired WGSL must declare the same @input names and types.");
    }
    const fields = parameters(source), numbers = fields.filter(({ image, name }) => !image && connected.includes(name));
    const images = [image, ...fields.filter(({ image }) => image)
      .map(({ name, type }) => type === "depth" ? levelsOf(inputs[name]) : inputs[name])];
    const first = images.find(Boolean);
    if (!first || numbers.some(({ name }) => inputs[name] === null)) return null;
    const { width, height } = first.texture, settings = { size: [width, height] };
    let initialize = "";
    for (const { name } of numbers) {
      settings[name] = inputs[name];
      initialize += `${name} = settings.${name}; `;
    }
    return { result: pass({ width, height, code: source, images, implicitImages: 1, settings, initialize, deep: config.deep }) };
  },
  display(context) {
    const { config, ports, output } = context;
    const reading = ({ name, type, initial, image }) => image ? ui.labelValue("", instruments.extent(ports[name].value, type === "depth"))
      : ports[name].connected ? ui.readout(ui.input(name)) : ui.labelValue("", initial);
    return [
      ui.ports(instruments.picturePanel(output("result"), instruments.lacking(ports) ?? "—"), { input: "image", output: "result" }),
      instruments.program(context, "source", validation),
      ...parameters(config.source).map(field => ui.ports(reading(field), { input: field.name })),
      ui.toggle("deep", { label: "16-bit" }),
    ];
  },
};
