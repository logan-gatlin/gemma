import { atMost, choice, input, node, number, output, ui } from "@gemma/core";
import { angles, home, lookAround } from "./orbit.ts";
import { largest, surfaceOf } from "./primitives.ts";
import { Surface } from "./surface.ts";
import { resize, viewer, type Dimension, type Pull } from "./viewer.ts";

const finest = 256, shapes = ["Box", "Sphere", "Plane"] as const, dimensions = ["width", "height", "depth"] as const;

const stepsOf = (divisions: number | null) => divisions === null ? null : Math.max(1, Math.round(divisions));
const sizesOf = (shape: string, read: (key: Dimension) => number | null) => dimensions.map((key, axis) =>
  shape === "Plane" && axis === 2 ? 0 : read(key));

export default node({
  name: "Mesh", accent: "#8fd0ff",
  description: "A box, sphere or plane with numbered faces",
  tags: ["geometry", "primitive", "solid", "3d", "box", "quad", "cube", "uv", "cuboid", "sphere", "ball", "ellipsoid", "plane", "card", "surface",
    "face", "normal", "triangles", "subdivide", "divisions"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/>
  </svg>`,
  types: {} as { data: { resize: Pull } },
  config: { shape: "Box", view: home },
  view: ["view"],
  inputs: {
    width: input(number(), 100, "How wide it is."),
    height: input(number(), 100, "How high it is."),
    depth: input(number(), 100, "How deep it is."),
    divisions: input(number(), 16, "How many pieces each side is cut into; more look smoother and bend better."),
  },
  when: { depth: ({ config }) => ["Box", "Sphere"].includes(config.shape) },
  validate: { shape: choice(...shapes), view: angles },
  outputs: { mesh: output(Surface, "The finished mesh.") },
  execute({ inputs, config }) {
    const { shape } = config, size = sizesOf(shape, key => inputs[key]);
    if (Math.max(...size.map(n => n ?? 0)) > largest) throw "The mesh is too large";
    const divisions = stepsOf(inputs.divisions);
    if (divisions !== null) atMost(divisions, finest, "divisions");
    return { mesh: surfaceOf(shape, size, divisions) };
  },
  actions: { look: lookAround, resize },
  display(context) {
    const { shape } = context.config, flat = shape === "Plane";
    const wired = Object.values(context.ports).some(port => port.connected);
    const mesh = context.outputs.mesh || wired ? context.outputs.mesh
      : surfaceOf(shape, sizesOf(shape, key => context.config[key]), stepsOf(context.config.divisions));
    return [
      viewer(context, { mesh, flat, effective: read => sizesOf(shape, read) }),
      ui.select("shape", { options: shapes }),
      ...dimensions.map(key => ui.number(key, { min: 0, step: 1 })),
      ui.number("divisions", { format: "integer", min: 1, max: finest, span: [1, 32] }),
    ];
  },
});
