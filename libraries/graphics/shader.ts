import { node, output, texture, typeOf, type Output, type Picture, type Table, setting, boolean } from "@gemma/core";
import { field, plate, readout, screen } from "@gemma/ui";
import { foresee } from "./foresee.ts";
import { isPicture } from "./pass.ts";
import { arrived, controls } from "./program.ts";
import { codeOf, judge, program, shaded, sourceType, type Inputs } from "./shading.ts";
import { extent, pixels, sizePort } from "./size.ts";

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
    source: setting(sourceType, start, "", { check: async (text: string) => judge(text, codeOf) }),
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
  display(given, now) {
    const { source, resize } = given;
    const { inputs, outputs, textures } = program(source), [lead] = inputs, main = lead?.type === "texture" ? lead.name : undefined;
    const first = textures.map(({ name }) => Reflect.get(given, name)).find(isPicture);
    return plate(
      screen(now.image, { width: 266, height: 154 }).ports({ input: main, output: "image" }),
      ...controls(inputs, main),
      ...outputs.map(({ name }) => readout(extent(now[name]), { color: "cable" }).ports({ output: name })),
      first && !typeOf("size") && field("resize", { label: "", names: [extent(first), "Own size"] }).ports({ input: "size" }),
      (resize || !first || !!typeOf("size")) && field("size"),
      field("source"),
    );
  },
});
