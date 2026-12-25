import { input, instruments, number, output, texture, ui } from "@gemma/core";
import { pull, ring } from "./ring.js";
import { surface } from "./surface.js";

export default {
  name: "Surface Blur",
  description: "Smooth the areas of a picture and keep its edges sharp",
  tags: ["bilateral", "edge preserving", "smart blur", "skin smoothing", "denoise", "noise reduction", "smooth", "cartoon", "soften skin"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M9 2V16" stroke-width="2"/><path d="M5.8 5.5V12.5M12.2 5.5V12.5" stroke-opacity=".5"/><path d="M2.8 7.5V10.5M15.2 7.5V10.5" stroke-opacity=".28"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to smooth."),
    radius: input(number(), 20, "How far each pixel spreads, in pixels."),
    tolerance: input(number(), 0.1, "How different two pixels may be and still mix, from 0 to 1."),
  },
  outputs: { image: output(texture(), "The smoothed picture.") },
  pixels: ["image"],
  execute({ inputs: { image, radius, tolerance } }) {
    if ([image, radius, tolerance].includes(null)) return null;
    return { image: surface(image, radius, Math.max(0.02, Math.min(1, tolerance))) };
  },
  actions: { pull },
  display(context) {
    const { ports, output } = context, radius = instruments.sample(context, "radius");
    return [
      ui.ports(instruments.picturePanel(output("image"), ring(ports, radius === null ? null : [radius, radius])), { input: "image", output: "image" }),
      ui.number("radius", { unit: "px", min: 0, step: 1 }),
      ui.number("tolerance", { format: "percentage", min: 0.02, max: 1 }),
    ];
  },
};
