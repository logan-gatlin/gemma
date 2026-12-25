import { input, instruments, output, texture, ui, union, vector } from "@gemma/core";
import { passes, shaderOf, whole } from "./pass.js";
import { feed, language, row, startsOf } from "./program.js";
import { pixels, widest } from "./resample.js";

const results = {
  picture: { adds: "var<private> NAME: vec4f;", format: "rgba16f", value: whole },
  gray: { adds: "var<private> NAME: f32;", format: "r32f", value: name => `vec4f(${name}, 0, 0, 1)` },
  vec2f: { adds: "var<private> NAME: vec2f;", format: "rg32f", value: name => `vec4f(${name}, 0, 1)` },
};
const { program, judge, page } = language({
  results, taken: ["at", "size", "resize", "smoothly", "toPixel", "fromMiddle", "draw"], hint: "Expected fn draw(at: vec2f) -> vec4f",
  place: i => `@group(0) @binding(${i + 2})`,
  tools: `fn look(picture: texture_2d<f32>, at: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, at / size, 0.0); }
fn toPixel(position: vec2f) -> vec2f { return 0.5 * size + vec2f(position.x, -position.y); }
fn fromMiddle(at: vec2f) -> vec2f { return vec2f(at.x - 0.5 * size.x, 0.5 * size.y - at.y); }
var<private> size: vec2f;`,
  words: [["at", "This pixel, from the top left"], ["size", "Width and height in pixels"], ["look(image, at)", "The color of a picture there"],
    ["toPixel(position)", "From the middle to a pixel"], ["fromMiddle(at)", "The other way around"]],
});

const start = `input image: picture, "The picture to work on.";
fn draw(at: vec2f) -> vec4f {
  return look(image, at);
}`;
const measure = { name: "size", type: "vec2f", parts: ["Width", "Height"], options: { min: 1, max: widest, step: 1 } };
function recipe({ code, initialize, also }, given, size) {
  return { ...given, code, settings: { ...given.settings, size }, implicitImages: 0, initialize: "size = settings.size; " + initialize, also };
}

export default {
  name: "Shader",
  description: "Make or change a picture with a small WGSL program. Its input lines become ports and controls",
  tags: ["wgsl", "gpu", "code", "program", "effect", "filter", "post", "generator", "image pass", "frame pass", "glsl", "pixel"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.5" y="2.5" width="15" height="13" rx="2"/><path d="M6.5 6.5 4 9l2.5 2.5M11.5 6.5 14 9l-2.5 2.5M9.8 5.5l-1.6 7"/>
  </svg>`,
  config: { source: start, resize: false },
  inputs: ({ config }) => ({
    ...program(config.source).ports,
    size: input(union(vector(2), texture()), [1920, 1080], "The width and height of the new picture, in pixels, or a picture to take them from."),
  }),
  outputs: ({ config }) => ({
    image: output(texture(), "The picture that the code makes."),
    ...Object.fromEntries(program(config.source).outputs.map(({ name, words }) => [name, output(texture(), words)])),
  }),
  labels: ({ config }) => ({ title: program(config.source).title }),
  pixels: ["image"],
  validate: { source: async text => judge(text, made => shaderOf(recipe(made, startsOf(made), [1, 1])).code) },
  execute({ config, inputs, connected }) {
    const made = program(config.source), { pictures, fault } = made;
    if (fault) throw fault;
    const first = connected.includes("size") || config.resize ? null : pictures.map(({ name }) => inputs[name]).find(Boolean), size = pixels(first ?? inputs.size);
    const given = size && feed(made, inputs);
    return given && passes({ width: size[0], height: size[1], ...recipe(made, given, size) });
  },
  display(context) {
    const { config, ports, output } = context, { inputs, outputs, pictures, fault } = program(config.source), [lead, ...rest] = inputs;
    const main = lead?.type === "picture" ? lead.name : null, image = output("image");
    const size = instruments.sample(context, "size"), wired = ports.size.connected, first = pictures.map(({ name }) => ports[name].value).find(Boolean);
    const strip = ui.select("resize", { labels: [instruments.extent(first), "Own size"] });
    const face = () => size?.texture ? ui.readout(instruments.extent(size)) : row(context, measure);
    return [
      ui.ports(instruments.picturePanel(image, { fault: fault ?? undefined }), { ...main && { input: main }, output: "image" }),
      ...(main ? rest : inputs).map(field => ui.ports(row(context, field), { input: field.name })),
      ...outputs.map(({ name }) => ui.ports(ui.readout(instruments.extent(output(name))), { output: name })),
      ui.ports(wired || !first ? face() : config.resize ? ui.column([strip, face()], { gap: "tight" }) : strip, { input: "size" }),
      page(),
    ];
  },
};
