import { boolean, color, gp, input, node, number, output, rgba, texture, optional, type Color, type Vector2 } from "@gemma/core";
import { canvas, column, field, plate, row, screen } from "@gemma/ui";
import { rgb } from "./light-dial.ts";
import { light, lights } from "./shapes.ts";

const side = 132;
const shape = (...points: readonly Vector2[]) => gp.trail(points, true);
const creases = "M66 3V44L3 80M66 44L129 80", foot = shape([42, 86], [66, 72], [90, 86], [66, 100]);
const block = [shape([42, 58], [66, 44], [90, 58], [66, 72]), shape([42, 58], [66, 72], [66, 100], [42, 86]), shape([90, 58], [66, 72], [66, 100], [90, 86])];

function room({ color, intensity, corners }: { readonly color: Color | null; readonly intensity: number | null; readonly corners: boolean | null }) {
  return canvas(side, side, p => {
    p.rect(0, 0, side, side, "glass");
    if (!color || intensity === null) return;
    p.rect(3, 3, side - 6, side - 6, { fill: rgb(color, intensity * 0.55), radius: 4 });
    if (corners) for (let width = 28; width > 1; width -= 3) {
      p.path(creases, { stroke: "#000000", width, opacity: 0.055 });
      p.path(foot, { stroke: "#000000", width: width / 1.5, opacity: 0.065 });
    }
    p.path(creases, { stroke: "#12191b", width: 1 });
    for (const face of block) p.path(face, { fill: rgb(color, intensity), stroke: "#12191b", width: 1 });
    p.rect(1.5, 1.5, side - 3, side - 3, { stroke: "#12191b", width: 3, radius: 5 });
  }).overflowHidden();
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
    intensity: input(number({ min: 0, unit: "%" }), 0.3, "How bright the light is, where 1 is normal."),
    color: input(color(), rgba(1, 1, 1), "The color of the light."),
    image: input(optional(texture()), null, "The surroundings that shine and are mirrored, as a picture all around.", { label: "Sky image" }),
    corners: input(boolean({ names: ["Even", "Dark corners"] }), true, "Whether less of this light gets into corners and gaps."),
  },
  outputs: { light: output(light(), "The light, for Render.") },
  execute({ intensity, color, image, corners }) {
    return intensity === null || !color || corners === null || image === null ? null
      : { light: lights.from({ color, intensity, corners, ...(image && { image }) }) };
  },
  display({ image, color, intensity, corners }) {
    return plate(
      row(column(field("intensity").width(137).height(57)), room({ color, intensity, corners }).ports({ output: "light" })),
      field("color"), field("corners"),
      image ? screen(image, { width: 276, height: 138 }).ports({ input: "image", at: 14 / 138 }) : field("image"),
    );
  },
});
