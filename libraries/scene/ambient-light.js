import { color, input, instruments, number, output, ui } from "@gemma/core";
import { lightShape } from "./shapes.js";

export default {
  name: "Ambient Light",
  description: "Light a scene evenly from all around",
  tags: ["light", "3d", "lighting", "fill light", "sky", "base light"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="3.2" fill="currentColor"/><path d="M13 3.6a6.8 6.8 0 0 1 0 10.8M5 14.4A6.8 6.8 0 0 1 5 3.6"/>
  </svg>`,
  inputs: {
    intensity: input(number(), 0.3, "How bright the light is, where 1 is normal."),
    color: input(color(), [1, 1, 1], "The color of the light."),
  },
  outputs: { light: output(lightShape, "The light, for Render.") },
  execute({ inputs: { intensity, color } }) {
    return intensity === null || !color ? null : { light: { color: color.slice(0, 3), intensity: Math.max(0, intensity) } };
  },
  display: context => [
    ui.ports(ui.number("intensity", { format: "percentage", min: 0 }), { input: "intensity", output: "light" }),
    ui.ports(instruments.colorField(context, "color", { alpha: false }), { input: "color" }),
  ],
};
