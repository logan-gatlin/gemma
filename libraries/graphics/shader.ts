import { instruments, node, output, texture, ui, type Input, type Output, type Picture, type Table, type Vector2 } from "@gemma/core";
import { passes, shaderOf, whole } from "./pass.ts";
import { feed, language, row, startsOf, type Fed, type Program } from "./program.ts";
import { places, tools } from "./shading.ts";
import { pixels, sizeField, sizePort } from "./size.ts";

const results = {
  picture: { adds: "var<private> NAME: vec4f;", format: "rgba16f" as const, value: whole },
  gray: { adds: "var<private> NAME: f32;", format: "r32f" as const, value: (name: string) => `vec4f(${name}, 0, 0, 1)` },
  vec2f: { adds: "var<private> NAME: vec2f;", format: "rg32f" as const, value: (name: string) => `vec4f(${name}, 0, 1)` },
};
const { program, judge, page } = language({
  results, tools, taken: ["resize", ...places], hint: "Expected fn draw(at: vec2f) -> vec4f",
  place: (i: number) => `@group(0) @binding(${i + 2})`,
  words: [["at", "This pixel, from the top left"], ["size", "Width and height in pixels"], ["look(image, at)", "The color of a picture there"],
    ["toPixel(position)", "From the middle to a pixel"], ["fromMiddle(at)", "The other way around"]],
});

const start = `input image: picture, "The picture to work on.";
fn draw(at: vec2f) -> vec4f {
  return look(image, at);
}`;
function recipe({ code, initialize, also }: Program, given: ReturnType<typeof startsOf>, size: Vector2) {
  return { ...given, code, settings: { ...given.settings, size }, initialize: "size = settings.size; " + initialize, also };
}

const isThere = (value: unknown): value is Picture => !!value;

export default node({
  name: "Shader",
  description: "Make or change a picture with a small WGSL program. Its input lines become ports and controls",
  tags: ["wgsl", "gpu", "code", "program", "effect", "filter", "post", "generator", "raymarching", "image pass", "frame pass", "glsl", "pixel"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.5" y="2.5" width="15" height="13" rx="2"/><path d="M6.5 6.5 4 9l2.5 2.5M11.5 6.5 14 9l-2.5 2.5M9.8 5.5l-1.6 7"/>
  </svg>`,
  config: { source: start, resize: false },
  inputs: ({ config }): Table<Input<Fed>> & { readonly size: typeof sizePort } => ({
    ...program(config.source).ports,
    size: sizePort,
  }),
  outputs: ({ config }): Table<Output<Picture>> => ({
    image: output(texture(), "The picture that the code makes."),
    ...Object.fromEntries(program(config.source).outputs.map(({ name, words }) => [name, output(texture(), words)])),
  }),
  labels: ({ config }) => ({ title: program(config.source).title }),
  validate: { source: async (text: string) => judge(text, made => shaderOf(recipe(made, startsOf(made), [1, 1])).code) },
  execute({ config, inputs, connected }) {
    const made = program(config.source), { pictures, fault } = made;
    if (fault !== null) throw fault;
    const first = connected.includes("size") || config.resize ? null : pictures.map(({ name }) => inputs[name]).find(isThere), size = pixels(first ?? inputs.size);
    const given = size && feed(made, inputs);
    return given && passes({ width: size[0], height: size[1], ...recipe(made, given, size) });
  },
  display(context) {
    const { config, ports, outputs } = context, { inputs, outputs: added, pictures, fault } = program(config.source), [lead, ...rest] = inputs;
    const main = lead?.type === "picture" ? lead.name : null, image = outputs.image;
    const wired = ports.size.connected, first = pictures.map(({ name }) => ports[name].value).find(isThere);
    const strip = first && ui.select("resize", { labels: [instruments.extent(first), "Own size"] });
    return [
      ui.ports(instruments.picturePanel(image, { fault: fault ?? undefined }), { ...main && { input: main }, output: "image" }),
      ...(main ? rest : inputs).map(field => ui.ports(row(context, field), { input: field.name })),
      ...added.map(({ name }) => ui.ports(ui.readout(instruments.extent(outputs[name])), { output: name })),
      ui.ports(wired || !strip ? sizeField(context) : config.resize ? ui.column([strip, sizeField(context)], { gap: "tight" }) : strip, { input: "size" }),
      page(),
    ];
  },
});
