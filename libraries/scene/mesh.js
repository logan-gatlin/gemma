import { array, choice, input, instruments, integer, number } from "@gemma/core";
import { largest, surfaceOf } from "./primitives.js";
import { Face, Surface } from "./surface.js";
import { controls, home, resize, turned, viewer } from "./viewer.js";

const mostDivisions = 32;

const shapes = ["Box", "Sphere", "Plane"], dimensions = ["width", "height", "depth"];

const positive = n => Number.isFinite(n) && n >= 0;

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
  config: { shape: "Box", divisions: 16, view: home },
  inputs: {
    width: input(number(), 1), height: input(number(), 1), depth: input(number(), 1),
  },
  when: { depth: { shape: ["Box", "Sphere"] } },
  validate: {
    shape: choice(...shapes),
    width: positive, height: positive, depth: positive,
    divisions: integer({ min: 1, max: mostDivisions }),
    view: v => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) && Math.abs(v[1]) <= 90,
  },
  outputs: { mesh: Surface, faces: array(Face) },
  execute({ inputs, config }) {
    const { shape } = config, size = sizesOf(shape, key => inputs[key]);
    if (Math.max(...size) > largest) throw "The mesh is too large.";
    return surfaceOf(shape, size, config.divisions);
  },
  actions: {
    turn: turned, resize,
    divide({ start, dx, data: { limit } }) {
      return { divisions: Math.min(limit, Math.max(1, start.divisions + Math.round(dx * 32))) };
    },
  },
  display(context) {
    const { shape, divisions } = context.config, flat = shape === "Plane";
    const wired = Object.values(context.ports).some(port => port.connected);
    const made = context.output("mesh") || wired
      ? { mesh: context.output("mesh"), faces: context.output("faces") }
      : surfaceOf(shape, sizesOf(shape, key => context.config[key]), divisions);
    return [
      viewer(context, { ...made, flat, effective: read => sizesOf(shape, read) }),
      instruments.bank("shape", shapes),
      controls(context, dimensions, mostDivisions),
    ];
  },
};
