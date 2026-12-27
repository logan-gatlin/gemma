import { boolean, color, input, node, number, output, texture, optional } from "@gemma/core";
import { field, knob, plate, row, screen } from "@gemma/ui";
import { light, lights } from "./shapes.ts";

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
    color: input(color(), [1, 1, 1], "The color of the light."),
    image: input(optional(texture()), null, "The surroundings that shine and are mirrored, as a picture all around."),
    corners: input(boolean({ names: ["Even", "Dark corners"] }), true, "Whether less of this light gets into corners and gaps."),
  },
  outputs: { light: output(light(), "The light, for Render.") },
  execute({ intensity, color, image, corners }) {
    return intensity === null || !color || corners === null || image === null ? null
      : { light: lights.from({ color, intensity, corners, ...(image && { image }) }) };
  },
  display({ image }) {
    return plate(
      row(knob("intensity"), field("intensity", { label: "" }).width(143).height(48).fontSize(20)).ports({ output: "light" }),
      field("color"), image ? screen(image, { width: 232, height: 116 }).ports({ input: "image" }) : field("image"),
      field("corners", { label: "" }),
    );
  },
});
