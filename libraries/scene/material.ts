import { choice, color, input, instruments, node, number, output, texture, ui, union, vector, type Picture, type Tools, setting, optional, typeOf } from "@gemma/core";
import { program } from "./shades.ts";
import { alphas, materialShape, shaderShape } from "./shapes.ts";

const wrapped = ["image", "normalMap", "heightMap", "roughness", "metalness"];
const width = 212, tall = 38, thumb = { x: 6, y: 5, width: 56, height: tall - 10 };
const isPicture = (value: number | Picture | null): value is Picture => typeof value === "object" && value !== null;

function row({ value, connected }: { readonly value: number | Picture | null; readonly connected: boolean }, note = "—", example?: (p: Tools) => void) {
  const { x, y, width: wide, height } = thumb, picture = isPicture(value) ? value : null;
  return ui.fill({ width, height: tall }, instruments.face(width, tall, p => {
    p.well(0, 0, width, tall);
    if (picture) p.picture(picture, x, y, wide, height, { align: "start", backed: true });
    else if (!connected) example?.(p);
    p.value(picture ? instruments.extent(picture) : connected ? "—" : note, { x: x + wide + 8, y: tall / 2, width: width - x - wide - 18, size: 15, color: picture ? instruments.mint : instruments.low });
  }));
}
const seat = (color: string) => (p: Tools) => {
  const { x, y, height: side } = thumb;
  p.path([0, 11, 22].map(at => `M${x + at} ${y}h6M${x + at} ${y + side}h6M${x} ${y + at}v6M${x + side} ${y + at}v6`).join(""), color, 1.4);
};

export default node({
  name: "Material",
  description: "Tint an object, make it dull, shiny or bumpy, wrap pictures onto its UVs, or show only the shadow on it",
  tags: ["material", "artwork", "uv", "texture", "shader", "tint", "3d", "pbr", "shadow", "catcher", "floor", "metal", "shiny", "glossy", "matte", "bump", "normal", "relief", "tile"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7"/><path d="M4 9a5 5 0 0 1 5-5M3 13Q12 16 14 4"/>
  </svg>`,
  settings: { alpha: setting(choice(...alphas), "Cutout") },
  inputs: ({ alpha }) => ({
    ...alpha !== "Shadow" && {
      roughness: input(union(number({ span: [0, 1], unit: "%" }), texture()), 1, "How dull the surface is, from 0 for a mirror to 1, or a picture where white is dull."),
      metalness: input(union(number({ span: [0, 1], unit: "%" }), texture()), 0, "How much it shines like metal, from 0 to 1, or a picture where white is metal."),
      tint: input(color(), [1, 1, 1], "The color of the surface."),
      image: input(optional(texture()), null, "The picture to wrap around the object."),
      normalMap: input(optional(texture()), null, "A purple picture that says which way each spot faces, for fine bumps in the light."),
      heightMap: input(optional(texture()), null, "A gray picture of bumps in the light, where white stands out and black lies deep."),
      ...typeOf("heightMap") !== undefined && { height: input(number(), 10, "How far white stands out in the height map, in scene units; below 0 it goes inward.") },
      ...wrapped.some(key => typeOf(key) !== undefined) && { repeat: input(union(number({ unit: "×" }), vector(2, { names: ["Across", "Up"], unit: "×" })), [1, 1], "How often the pictures repeat across the object and up.") },
      surfaceShader: input(optional(shaderShape), null, "Your own code for how the surface looks."),
    },
  }),
  outputs: { material: output(materialShape, "The look, for Object.") },
  execute({ config, inputs }) {
    const { tint = [1, 1, 1], image, normalMap, heightMap, height = 10, repeat = [1, 1], surfaceShader: shader, roughness = 1, metalness: metal = 0 } = inputs;
    if (!tint || roughness === null || metal === null || height === null || repeat === null || [image, normalMap, heightMap, shader].includes(null)) return null;
    const many = typeof repeat === "number" ? [repeat, repeat] as const : repeat;
    return { material: {
      tint: [tint[0], tint[1], tint[2], tint[3] ?? 1], alpha: config.alpha, roughness, metal,
      ...(image && { image }), ...(shader && { shader }), ...(normalMap && { normalMap }), ...(heightMap && { heightMap, height }),
      ...(many.some(n => n !== 1) && { repeat: many }),
    } };
  },
  display(context) {
    const { ports } = context, { image, normalMap, heightMap, surfaceShader: shader } = ports;
    const share = (name: "roughness" | "metalness") => isPicture(ports[name].value) ? ui.ports(row(ports[name]), { input: name })
      : ui.number(name, { min: 0, max: 1 });
    return [
      ui.ports(instruments.colorField(context, "tint"), { input: "tint" }),
      ui.ports(row(image, "Solid"), { input: "image", output: "material" }),
      ui.ports(row(normalMap, "Purple picture", seat("#a397ff")), { input: "normalMap" }),
      ui.ports(row(heightMap, "Gray picture", seat("#b4babb")), { input: "heightMap" }),
      ui.number("height"),
      share("roughness"),
      share("metalness"),
      ui.vector("repeat"),
      ui.ports(ui.readout(shader.value && (program(shader.value.source).title ?? "WGSL code"), { note: "Lit by scene" }), { input: "surfaceShader" }),
      ui.select("alpha"),
    ];
  },
});
