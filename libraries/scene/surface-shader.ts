import { node, output, setting } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { foresee } from "@gemma/graphics/foresee.ts";
import { ownTextures } from "@gemma/graphics/pass.ts";
import { arrived, controls, feed } from "@gemma/graphics/program.ts";
import { judge, sourceType, program } from "./shades.ts";
import { shaderShape, standard } from "./shapes.ts";
import { shading } from "./wgsl.ts";

export default node({
  name: ({ source }) => program(source).title ?? "Surface Shader",
  description: "Write WGSL code for the color of a visible surface. Its input lines become ports and controls",
  tags: ["material", "emissive", "wgsl", "gpu", "render", "shader", "code"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 4.5 1.5 9l4 4.5M12.5 4.5l4 4.5-4 4.5M11 2 7 16"/>
  </svg>`,
  settings: { source: setting(sourceType, standard.source, "", { check: async (text: string) => judge(text, shading) }) },
  inputs: ({ source }) => program(source).ports,
  outputs: { surfaceShader: output(shaderShape, "The code, for Material or Render.") },
  execute(given) {
    const { source } = given, made = program(source);
    if (made.fault !== null) throw made.fault;
    foresee(() => [shading(made)]);
    const fed = feed(made, arrived(made, given)), { most, shared } = ownTextures(), count = made.textures.length + (shared ? made.arrays.length : 0);
    if (count > most) throw `This graphics card takes only ${most} textures${shared ? " and lists" : ""} in a Surface Shader, and this code has ${count}.`;
    return fed && { surfaceShader: {
      source, numbers: fed.numbers,
      images: fed.images.map(picture => picture ? { picture } : {}), lists: fed.lists.map(numbers => ({ numbers: Array.from(numbers) })),
    } };
  },
  display({ source }) {
    const { inputs } = program(source), [first] = inputs, main = first?.type === "texture" ? first.name : undefined;
    return plate(field("source").width(284).ports({ input: main, output: "surfaceShader" }), ...controls(inputs, main));
  },
});
