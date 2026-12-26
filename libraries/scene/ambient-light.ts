import { boolean, color, gp, input, instruments, mediaError, node, number, output, texture, ui, type Picture } from "@gemma/core";
import { glass } from "./rows.ts";
import { lightShape } from "./shapes.ts";

const wide = 212, high = 28, rim = 3;
function surroundings(picture: Picture | null) {
  if (picture && mediaError(picture)) return instruments.picturePanel(picture, { width: wide, height: high });
  const w = wide - 2 * rim, h = high - 2 * rim, ink = { stroke: instruments.dim, strokeWidth: 1.4 };
  const view = gp.div().sizeFull().relative().child(glass(draw => {
    if (picture) return;
    draw.circle(158, 10, 4, ink);
    draw.path("M8 21H204M8 21L30 11L41 16L58 6L84 21M71 14L82 9L106 21M118 21Q140 13 164 21M176 21L188 13L200 21", ink);
  }));
  if (picture) view.child(gp.div().absolute().inset(rim).overflowHidden().child(
    gp.image(picture, { width: w, height: w / 2 }).absolute().left(0).top((h - w / 2) / 2)));
  return ui.fixed(wide, high, view);
}

export default node({
  name: "Ambient Light",
  description: "Light a scene from all around, evenly or with a picture",
  tags: ["light", "3d", "lighting", "fill light", "sky", "base light", "hdri", "environment map", "reflection", "surroundings", "shadows", "brighten"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="3.2" fill="currentColor"/><path d="M13 3.6a6.8 6.8 0 0 1 0 10.8M5 14.4A6.8 6.8 0 0 1 5 3.6"/>
  </svg>`,
  inputs: {
    intensity: input(number(), 0.3, "How bright the light is, where 1 is normal."),
    color: input(color(), [1, 1, 1], "The color of the light."),
    image: input(texture(), null, "The surroundings that shine and are mirrored, as a picture all around.", { role: "optional" }),
    corners: input(boolean(), true, "Whether less of this light gets into corners and gaps."),
  },
  outputs: { light: output(lightShape, "The light, for Render.") },
  execute({ inputs: { intensity, color, image, corners }, connected }) {
    return intensity === null || !color || corners === null || connected.includes("image") && !image ? null
      : { light: { color: [color[0], color[1], color[2]], intensity: Math.max(0, intensity), corners, ...(image && { image }) } };
  },
  display: context => [
    ui.ports(ui.number("intensity", { format: "percentage", min: 0 }), { input: "intensity", output: "light" }),
    ui.ports(instruments.colorField(context, "color", { alpha: false }), { input: "color" }),
    ui.ports(surroundings(context.ports.image.value), { input: "image" }),
    ui.select("corners", { labels: ["Even", "Dark corners"] }),
  ],
});
