import { instruments, node, output, texture, ui, type Output, type Picture, type Port, type Table, setting, string, boolean, typeOf } from "@gemma/core";
import { foresee } from "./foresee.ts";
import { arrived, isPicture, row } from "./program.ts";
import { codeOf, judge, page, program, shaded, type Inputs } from "./shading.ts";
import { pixels, sizeField, sizePort } from "./size.ts";

const start = `input image: texture, "The texture to work on.";
fn draw(at: vec2f) -> vec4f {
  return look(image, at);
}`;

export default node({
  name: ({ source }) => program(source).title ?? "Shader",
  description: "Make or change a texture with WGSL code. Its input lines become ports and controls",
  tags: ["wgsl", "gpu", "code", "program", "effect", "filter", "post", "generator", "raymarching", "image pass", "frame pass", "glsl", "pixel"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.5" y="2.5" width="15" height="13" rx="2"/><path d="M6.5 6.5 4 9l2.5 2.5M11.5 6.5 14 9l-2.5 2.5M9.8 5.5l-1.6 7"/>
  </svg>`,
  settings: {
    source: setting(string({ language: "wgsl" }), start, "", { check: async (text: string) => judge(text, codeOf) }),
    resize: setting(boolean(), false),
  },
  inputs: ({ source }) => ({
    ...program(source).ports,
    size: sizePort,
  }),
  outputs: ({ source }): Table<Output<Picture>> => ({
    image: output(texture(), "The texture that the code makes."),
    ...Object.fromEntries(program(source).outputs.map(({ name, words }) => [name, output(texture(), words)])),
  }),
  execute({ source, resize, size, ...inputs }) {
    const made = program(source), given = arrived(made, inputs), own = typeOf("size") || resize || !made.textures.some(({ name }) => isPicture(given[name]));
    if (made.fault === null) foresee(() => [codeOf(made)]);
    return shaded(source, { ...given, size: own ? pixels(size) : undefined } as Inputs);
  },
  display(context) {
    const { config, ports, outputs, error } = context, { inputs, outputs: added, textures } = program(config.source), [lead, ...rest] = inputs;
    const main = lead?.type === "texture" ? lead.name : null, image = outputs.image;
    const wired = ports.size.connected, first = textures.map(({ name }) => (ports as Table<Port>)[name].value).find(isPicture);
    const strip = first && ui.select("resize", { labels: [instruments.extent(first), "Own size"] });
    return [
      ui.ports(instruments.picturePanel(image, { fault: error ?? undefined }), { ...main && { input: main }, output: "image" }),
      ...(main ? rest : inputs).map(field => ui.ports(row(context, field), { input: field.name })),
      ...added.map(({ name }) => ui.ports(ui.readout(instruments.extent(outputs[name])), { output: name })),
      ui.ports(wired || !strip ? sizeField(context) : config.resize ? ui.column([strip, sizeField(context)], { gap: "tight" }) : strip, { input: "size" }),
      page(),
    ];
  },
});
