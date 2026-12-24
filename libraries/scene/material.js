import { choice, color, gp, input, instruments, mediaError, number, role, texture, ui } from "@gemma/core";
import { glass, reading } from "./rows.js";
import { program } from "./shades.js";
import { materialShape, shaderShape } from "./shapes.js";

const wide = 212, high = 28, rim = 3;
function surroundings(picture) {
  if (picture && mediaError(picture)) return instruments.picturePanel(picture, { width: wide, height: high });
  const w = wide - 2 * rim, h = high - 2 * rim, ink = { stroke: instruments.dim, strokeWidth: 1.4 };
  const view = gp.div().sizeFull().relative().child(glass(draw => {
    if (picture) return;
    draw.circle(158, 10, 4, ink);
    draw.path("M8 21H204M8 21L30 11L41 16L58 6L84 21M71 14L82 9L106 21M118 21Q140 13 164 21M176 21L188 13L200 21", ink);
  }));
  if (picture) view.child(gp.div().absolute().inset(rim).overflowHidden().child(
    gp.image(picture, { width: w, height: w / 2 }).absolute().left(0).top((h - w / 2) / 2).size(w, w / 2)));
  return ui.fixed(wide, high, view);
}

export default {
  name: "Material",
  description: "Tint an object, wrap a picture onto its UVs and choose its surface shader",
  tags: ["material", "artwork", "uv", "texture", "shader", "tint", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7"/><path d="M4 9a5 5 0 0 1 5-5M3 13Q12 16 14 4"/>
  </svg>`,
  config: { finish: "Matte", alpha: "Cutout" },
  validate: { finish: choice("Matte", "Physical"), alpha: choice("Cutout", "Blend") },
  inputs: {
    roughness: input(number(), 0.35), metal: input(number(), 0), environment: role("optional", texture()),
    tint: role("optional", color()),
    image: role("optional", texture()), shader: role("optional", shaderShape),
  },
  when: { roughness: { finish: "Physical" }, metal: { finish: "Physical" }, environment: { finish: "Physical" } },
  outputs: { material: materialShape },
  labels: { inputs: { metal: "Metalness", shader: "Surface shader" } },
  pixels: ["environment"],
  execute({ config, inputs, connected }) {
    const { tint, image, shader, roughness, metal, environment } = inputs;
    if (connected.some(key => inputs[key] == null)) return null;
    return { material: {
      tint: tint ? [...tint.slice(0, 3), tint[3] ?? 1] : [1, 1, 1, 1],
      alpha: config.alpha,
      ...(config.finish === "Physical" && { roughness, metal, ...(environment && { environment }) }),
      ...(image && { image }), ...(shader && { shader }),
    } };
  },
  display(context) {
    const { ports } = context, { image, shader, environment } = ports, size = image.value?.texture;
    return [
      instruments.bank("finish", ["Matte", "Physical"]),
      ui.ports(instruments.colorField(context, "tint", { color: [1, 1, 1] }), { input: "tint" }),
      ui.ports(reading(size ? size.width + " × " + size.height : "Solid", !!size),
        { input: "image", output: "material" }),
      ui.ports(reading(shader.value ? program(shader.value.source).title ?? "WGSL code" : "Lit by scene", !!shader.value), { input: "shader" }),
      ui.number("roughness", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.number("metal", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.ports(surroundings(environment.value), { input: "environment" }),
      instruments.bank("alpha", ["Cutout", "Blend"]),
    ];
  },
};
