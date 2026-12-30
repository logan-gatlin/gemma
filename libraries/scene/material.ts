import { gp, rgba, toLight, toScreen, type Color, type Names, type Picture, type Span, type Unit } from "@gemma/core";
import { clamp, plugged } from "@gemma/core/internal.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { sphere } from "./light-dial.ts";
import { canvas, field, plate, readout } from "@gemma/ui";
import { isPicture } from "@gemma/graphics/pass.ts";
import { extent } from "@gemma/graphics/size.ts";
import { program } from "./shades.ts";
import { alphas, materials, type Material as Surface, type Shader } from "./shapes.ts";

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

type Finish = Unit<"%"> & Span<0, 1> | Picture;
type Times = Unit<"×">;
type Repeat = Times | readonly [Times, Times] & Names<["Across", "Up"]>;
type Row = {
  /** How dull the surface is, from 0 for a mirror to 1, or a picture where white is dull. */
  roughness: Finish | null;
  /** How much it shines like metal, from 0 to 1, or a picture where white is metal. */
  metalness: Finish | null;
  /** The color of the surface. */
  tint: Color | null;
  /** The picture to wrap around the object. */
  image?: Picture | null;
  /** A purple picture that says which way each spot faces, for fine bumps in the light. */
  normalMap?: Picture | null;
  /** A gray picture of bumps in the light, where white stands out and black lies deep. */
  heightMap?: Picture | null;
  /** How far white stands out in the height map, in scene units; below 0 it goes inward. */
  height: number | null;
  /** How often the pictures repeat across the object and up. */
  repeat: Repeat | null;
  /** Your own code for how the surface looks. */
  surfaceShader?: Shader | null;
};

type Result = {
  /** The look, for Object. */
  material: Surface | null;
};

export default class Material {
  static meta = {
    name: "Material",
    description: "Tint an object, make it dull, shiny or bumpy, wrap pictures onto its UVs, or show only the shadow on it",
    tags: ["material", "artwork", "uv", "texture", "shader", "tint", "3d", "pbr", "shadow", "catcher", "floor", "metal", "shiny", "glossy", "matte", "bump", "normal", "relief", "tile"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
      <circle cx="9" cy="9" r="7"/><path d="M4 9a5 5 0 0 1 5-5M3 13Q12 16 14 4"/>
    </svg>`,
  };
  alpha: typeof alphas[number] = base.alpha;
  roughness: Finish = base.roughness;
  metalness: Finish = base.metal;
  tint: Color = Object.freeze(rgba(1, 1, 1));
  height = base.height;
  repeat: Repeat = Object.freeze([1, 1]);

  execute(rows: readonly Row[]): Result[] {
    if (this.alpha === "Shadow") return rows.map(() => ({ material: materials.from({ alpha: "Shadow" }) }));
    const mapped = plugged("heightMap"), tiled = wrapped.some(plugged);
    return rows.map(given => {
      const { tint, image, normalMap, heightMap, surfaceShader: shader, roughness, metalness: metal } = given;
      const height = mapped ? given.height : base.height, repeat = tiled ? given.repeat : 1;
      if (!tint || roughness === null || metal === null || height === null || repeat === null || [image, normalMap, heightMap, shader].includes(null)) return { material: null };
      return { material: materials.from({
        tint, alpha: this.alpha, roughness, metal, height,
        ...(image && { image }), ...(shader && { shader }), ...(normalMap && { normalMap }), ...(heightMap && { heightMap }),
        ...([repeat].flat().some(n => n !== 1) && { repeat }),
      }) };
    });
  }

  display(given: Row) {
    const { tint, image, normalMap, heightMap, surfaceShader: shader, roughness, metalness } = given;
    const mode = field("alpha", { label: "" }).width(244);
    if (this.alpha === "Shadow") {
      const card = plate(mode.ports({ output: "material" }));
      for (const name of [...wrapped, "tint", "height", "repeat", "surfaceShader"]) card.hide(name);
      return card;
    }
    const mapped = plugged("heightMap"), tiled = wrapped.some(plugged);
    const share = (name: "roughness" | "metalness", value: number | Picture | null | undefined) =>
      isPicture(value) ? map(name, value) : field(name, { min: 0, max: 1 });
    const plain = !["image", "normalMap", "heightMap"].some(plugged) && tint && typeof roughness === "number" && typeof metalness === "number"
      ? sample(tint, roughness, metalness) : null;
    const card = plate(
      mode, field("tint").ports({ output: "material" }),
      ...plain ? [plain] : [map("image", image), map("normalMap", normalMap), map("heightMap", heightMap)],
      mapped && field("height"),
      share("roughness", roughness), share("metalness", metalness),
      tiled && field("repeat"),
      shader ? readout(program(shader.source).title ?? "WGSL").ports({ input: "surfaceShader" }) : field("surfaceShader"),
    );
    if (!mapped) card.hide("height");
    if (!tiled) card.hide("repeat");
    return card;
  }
}
