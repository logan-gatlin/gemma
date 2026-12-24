import { choice, input, instruments, number, ui } from "@gemma/core";
import { angles, home } from "./orbit.js";
import { largest, surfaceOf } from "./primitives.js";
import { stepsOf, Surface } from "./surface.js";
import { width as glassWidth, lookAround, resize, viewer } from "./viewer.js";

const finest = 256, shapes = ["Box", "Sphere", "Plane"], dimensions = ["width", "height", "depth"];

const sizesOf = (shape, read) => dimensions.map((key, axis) =>
  shape === "Plane" && axis === 2 ? 0 : read(key));

export default {
  name: "Mesh", accent: "#8fd0ff",
  description: "A box, sphere or plane with numbered faces",
  tags: ["3d", "geometry", "primitive", "solid", "box", "cube", "cuboid", "sphere", "ball", "ellipsoid", "plane",
    "quad", "card", "surface", "face", "uv", "normal", "triangles"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/>
  </svg>`,
  config: { shape: "Box", view: home },
  view: ["view"],
  inputs: {
    width: input(number(), 1), height: input(number(), 1), depth: input(number(), 1),
    divisions: input(number(), 16),
  },
  when: { depth: { shape: ["Box", "Sphere"] } },
  validate: { shape: choice(...shapes), view: angles },
  outputs: { mesh: Surface },
  execute({ inputs, config }) {
    const { shape } = config, size = sizesOf(shape, key => inputs[key]);
    if (Math.max(...size) > largest) throw "The mesh is too large.";
    return { mesh: surfaceOf(shape, size, stepsOf(inputs.divisions, finest)) };
  },
  actions: { look: lookAround, resize },
  display(context) {
    const { shape } = context.config, flat = shape === "Plane";
    const wired = Object.values(context.ports).some(port => port.connected);
    const mesh = context.output("mesh") || wired ? context.output("mesh")
      : surfaceOf(shape, sizesOf(shape, key => context.config[key]), stepsOf(context.config.divisions, finest));
    return [
      viewer(context, { mesh, flat, effective: read => sizesOf(shape, read) }),
      instruments.bank("shape", shapes),
      ui.column([
        ...dimensions.map(key => instruments.scaleField(context, key, { width: glassWidth, min: 0, step: 0.01, pitch: 0.1 })),
        instruments.scaleField(context, "divisions", { width: glassWidth, min: 1, max: finest, format: "integer", span: [1, 32] }),
      ], { gap: "joined" }),
    ];
  },
};
