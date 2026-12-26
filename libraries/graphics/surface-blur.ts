import { input, instruments, node, number, output, texture, ui } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { pull, ring } from "./ring.ts";
import { surface } from "./surface.ts";

export default node({
  name: "Surface Blur",
  description: "Smooth the areas of a picture and keep its edges sharp",
  tags: ["bilateral", "edge preserving", "smart blur", "skin smoothing", "denoise", "noise reduction", "smooth", "cartoon", "soften skin", "beauty"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M9 2V16" stroke-width="2"/><path d="M5.8 5.5V12.5M12.2 5.5V12.5" stroke-opacity=".5"/><path d="M2.8 7.5V10.5M15.2 7.5V10.5" stroke-opacity=".28"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to smooth."),
    radius: input(number({ min: 0, unit: "px" }), 20, "How far each pixel spreads, in pixels."),
    tolerance: input(number({ min: 0.02, max: 1, unit: "%" }), 0.1, "How different two pixels may be and still mix, from 0 to 1."),
  },
  outputs: { image: output(texture(), "The smoothed picture.") },
  execute({ inputs }) {
    if (!filled(inputs)) return null;
    const { image, radius, tolerance } = inputs;
    return { image: surface(image, radius, tolerance) };
  },
  actions: { pull },
  display(context) {
    const { ports, outputs } = context, radius = instruments.sample(context, "radius");
    return [
      ui.ports(instruments.picturePanel(outputs.image, ring(ports, radius === null ? null : [radius, radius])), { input: "image", output: "image" }),
      ui.number("radius", { step: 1 }),
      ui.number("tolerance"),
    ];
  },
});
