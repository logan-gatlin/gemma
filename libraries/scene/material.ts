import { choice, color, gp, input, rgba, toLight, toScreen, type Color, node, number, output, texture, union, vector, setting, optional, typeOf, type Picture } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { sphere } from "./light-dial.ts";
import { canvas, field, plate, readout } from "@gemma/ui";
import { isPicture } from "@gemma/graphics/pass.ts";
import { extent } from "@gemma/graphics/size.ts";
import { program } from "./shades.ts";
import { alphas, material, materials, shaderShape } from "./shapes.ts";

const base = materials.from();
const wrapped = ["image", "normalMap", "heightMap", "roughness", "metalness"];
function sample(tint: Color, roughness: number, metalness: number) {
  const metal = clamp(metalness), blur = Math.max(0.03, clamp(roughness) ** 4), color = three(i => toLight(tint[i] ?? 0));
  return canvas(244, 146, p => {
    p.rect(0, 0, 244, 146, "glass");
    p.rect(0, 0, 244, 146, { opacity: tint[3] }, () => sphere(p, [122, 73], 56, [-0.4, 0.48, Math.sqrt(1 - 0.4 ** 2 - 0.48 ** 2)], t => {
      const shine = blur / (1 + (blur - 1) * t ** 2) ** 2;
      return gp.hex(three(i => {
        const reflected = 0.04 + (color[i] - 0.04) * metal, diffuse = color[i] * (1 - metal) * 0.82;
        return toScreen(clamp(color[i] * 0.09 + diffuse * t + reflected * shine * 0.24));
      }));
    }));
  }).ports({ input: "image", at: 0.16 }).ports({ input: "normalMap" }).ports({ input: "heightMap", at: 0.84 });
}

function map(input: string, picture?: Picture | null) {
  if (!picture) return field(input);
  return canvas(244, 62, p => {
    p.rect(0, 0, 244, 62, "glass");
    p.show(picture, 5, 5, 91, 52);
    p.show(extent(picture), 100, 6, 134, 50, { color: "cable", size: 15, align: "end" });
  }).ports({ input });
}

export default node({
  name: "Material",
  description: "Tint an object, make it dull, shiny or bumpy, wrap pictures onto its UVs, or show only the shadow on it",
  tags: ["material", "artwork", "uv", "texture", "shader", "tint", "3d", "pbr", "shadow", "catcher", "floor", "metal", "shiny", "glossy", "matte", "bump", "normal", "relief", "tile"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7"/><path d="M4 9a5 5 0 0 1 5-5M3 13Q12 16 14 4"/>
  </svg>`,
  settings: { alpha: setting(choice(...alphas), base.alpha) },
  inputs: ({ alpha }) => ({
    ...alpha !== "Shadow" && {
      roughness: input(union(number({ span: [0, 1], unit: "%" }), texture()), base.roughness, "How dull the surface is, from 0 for a mirror to 1, or a picture where white is dull."),
      metalness: input(union(number({ span: [0, 1], unit: "%" }), texture()), base.metal, "How much it shines like metal, from 0 to 1, or a picture where white is metal."),
      tint: input(color(), rgba(1, 1, 1), "The color of the surface."),
      image: input(optional(texture()), null, "The picture to wrap around the object."),
      normalMap: input(optional(texture()), null, "A purple picture that says which way each spot faces, for fine bumps in the light."),
      heightMap: input(optional(texture()), null, "A gray picture of bumps in the light, where white stands out and black lies deep."),
      ...typeOf("heightMap") !== undefined && { height: input(number(), base.height, "How far white stands out in the height map, in scene units; below 0 it goes inward.") },
      ...wrapped.some(key => typeOf(key) !== undefined) && { repeat: input(union(number({ unit: "×" }), vector(2, { names: ["Across", "Up"], unit: "×" })), [1, 1], "How often the pictures repeat across the object and up.") },
      surfaceShader: input(optional(shaderShape), null, "Your own code for how the surface looks."),
    },
  }),
  outputs: { material: output(material(), "The look, for Object.") },
  execute(given) {
    const { tint = base.tint, image, normalMap, heightMap, height, repeat = 1, surfaceShader: shader, roughness, metalness: metal } = given;
    if (!tint || roughness === null || metal === null || height === null || repeat === null || [image, normalMap, heightMap, shader].includes(null)) return null;
    return { material: materials.from({
      tint, alpha: given.alpha, roughness, metal, height,
      ...(image && { image }), ...(shader && { shader }), ...(normalMap && { normalMap }), ...(heightMap && { heightMap }),
      ...([repeat].flat().some(n => n !== 1) && { repeat }),
    }) };
  },
  display(given) {
    const { alpha, tint, image, normalMap, heightMap, surfaceShader: shader, roughness, metalness } = given;
    const mode = field("alpha", { label: "" }).width(244);
    if (alpha === "Shadow") return plate(mode.ports({ output: "material" }));
    const share = (name: "roughness" | "metalness", value: number | Picture | null | undefined) =>
      isPicture(value) ? map(name, value) : field(name, { min: 0, max: 1 });
    const plain = !["image", "normalMap", "heightMap"].some(key => typeOf(key)) && tint && typeof roughness === "number" && typeof metalness === "number"
      ? sample(tint, roughness, metalness) : null;
    return plate(
      mode, field("tint").ports({ output: "material" }),
      ...plain ? [plain] : [map("image", image), map("normalMap", normalMap), map("heightMap", heightMap)],
      typeOf("heightMap") !== undefined && field("height"),
      share("roughness", roughness), share("metalness", metalness),
      wrapped.some(key => typeOf(key) !== undefined) && field("repeat"),
      shader ? readout(program(shader.source).title ?? "WGSL").ports({ input: "surfaceShader" }) : field("surfaceShader"),
    );
  },
});
