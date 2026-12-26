import { choice, color, input, instruments, node, number, output, texture, ui } from "@gemma/core";
import { program } from "./shades.ts";
import { alphas, materialShape, shaderShape } from "./shapes.ts";

const lit = ({ config }: { readonly config: { readonly alpha: string } }) => config.alpha !== "Shadow";

export default node({
  name: "Material",
  description: "Tint an object, wrap a picture onto its UVs, choose its surface shader or show only the shadow on it",
  tags: ["material", "artwork", "uv", "texture", "shader", "tint", "3d", "pbr", "shadow", "catcher", "floor", "metal", "shiny", "glossy", "matte"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7"/><path d="M4 9a5 5 0 0 1 5-5M3 13Q12 16 14 4"/>
  </svg>`,
  config: { alpha: "Cutout" },
  validate: { alpha: choice(...alphas) },
  when: { tint: lit, roughness: lit, metalness: lit, image: lit, surfaceShader: lit },
  inputs: {
    roughness: input(number(), 1, "How dull the surface is, from 0 for a mirror to 1."),
    metalness: input(number(), 0, "How much it shines like metal, from 0 to 1."),
    tint: input(color(), [1, 1, 1], "The color of the surface."),
    image: input(texture(), null, "The picture to wrap around the object.", { role: "optional" }),
    surfaceShader: input(shaderShape, null, "Your own code for how the surface looks.", { role: "optional" }),
  },
  outputs: { material: output(materialShape, "The look, for Object.") },
  execute({ config, inputs, connected }) {
    const { tint, image, surfaceShader: shader, roughness, metalness: metal } = inputs;
    if (!tint || roughness === null || metal === null || connected.some(key => inputs[key] == null)) return null;
    return { material: {
      tint: [tint[0], tint[1], tint[2], tint[3] ?? 1], alpha: config.alpha, roughness, metal,
      ...(image && { image }), ...(shader && { shader }),
    } };
  },
  display(context) {
    const { ports } = context, { image, surfaceShader: shader } = ports;
    return [
      ui.ports(instruments.colorField(context, "tint"), { input: "tint" }),
      ui.ports(ui.readout(instruments.extent(image.value), { note: "Solid" }), { input: "image", output: "material" }),
      ui.ports(ui.readout(shader.value && (program(shader.value.source).title ?? "WGSL code"), { note: "Lit by scene" }), { input: "surfaceShader" }),
      ui.number("roughness", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.number("metalness", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.select("alpha", { options: alphas }),
    ];
  },
});
