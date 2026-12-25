import { color, gp, input, instruments, number, output, ui } from "@gemma/core";
import { drawing, ellipse, markup, polyline, rgba } from "@gemma/graphics";

const width = 264, height = 150;

function rays(count, near, far) {
  return Array.from({ length: count }, (_, i) => {
    const angle = 2 * Math.PI * i / count, x = Math.cos(angle), y = Math.sin(angle);
    return polyline([[near * x, near * y], [far * x, far * y]]);
  });
}

function sun(size, count, shine) {
  const [r, g, b, a] = rgba(shine);
  const disc = {
    path: { contours: [ellipse({ width: size, height: size })] },
    fill: {
      gradient: "Radial", from: [0, 0], to: [size / 2, 0],
      stops: [[0, 1, 1, 0.8, 1], [1, r, g, b, a]],
    },
  };
  const beams = {
    path: { contours: rays(count, 0.65 * size, 0.95 * size) },
    stroke: {
      paint: [r, g, b, a], width: size / 14,
      dash: [], offset: 0, cap: "Round", join: "Round",
    },
  };
  return { layers: [beams, disc] };
}

function view(made) {
  const image = made ? markup(made, { width, height, scale: 0.18 }) : "";
  const room = `viewBox="0 0 ${width} ${height}"`;
  return gp.svg(`<svg ${room}>${image}</svg>`, { width, height });
}

export default {
  name: "Sun",
  description: "A disc with rays around it",
  accent: "#ffb45f",
  inputs: {
    size: input(number(), 400, "How wide the disc is."),
    rays: input(number(), 12, "How many rays it has."),
    color: input(color(), [1, 0.62, 0.2], "The color of the rays and the rim."),
  },
  outputs: { drawing: output(drawing(), "The sun, painted.") },
  execute({ inputs }) {
    if (Object.values(inputs).includes(null)) return null;
    return { drawing: sun(inputs.size, Math.max(0, Math.round(inputs.rays)), inputs.color) };
  },
  display(context) {
    const { drawing } = context.outputs;
    return [
      ui.ports(ui.fixed(width, height, view(drawing)), { output: "drawing" }),
      ui.number("size", { min: 0, step: 10 }),
      ui.number("rays", { min: 0, max: 60, step: 1, format: "integer" }),
      ui.ports(instruments.colorField(context, "color"), { input: "color" }),
    ];
  },
};
