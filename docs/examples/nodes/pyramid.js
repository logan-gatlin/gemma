import { createMesh, input, mesh, number, output, ui, vector } from "@gemma/core";

const minus = (a, b) => a.map((n, i) => n - b[i]);
const cross = ([a, b, c], [d, e, f]) => [b * f - c * e, c * d - a * f, a * e - b * d];
const unit = a => a.map(n => n / (Math.hypot(...a) || 1));
const attributes = { position: vector(3), normal: vector(3) };

function triangles(half, height) {
  const top = [0, height, 0];
  const [a, b, c, d] = [[-half, half], [half, half], [half, -half], [-half, -half]]
    .map(([x, z]) => [x, 0, z]);
  return [[a, b, top], [b, c, top], [c, d, top], [d, a, top], [a, d, c], [a, c, b]];
}

export default {
  name: "Pyramid",
  description: "Four sides that meet at the top",
  accent: "#8cc8ff",
  inputs: {
    width: input(number(), 200, "How long each side of the ground is."),
    height: input(number(), 160, "How high the top is."),
  },
  outputs: { mesh: output(mesh(attributes), "The pyramid.") },
  execute({ inputs: { width, height } }) {
    if (width === null || height === null) return null;
    const sides = triangles(width / 2, height), position = [], normal = [];
    for (const [a, b, c] of sides) {
      const out = unit(cross(minus(b, a), minus(c, a)));
      position.push(...a, ...b, ...c);
      normal.push(...out, ...out, ...out);
    }
    return { mesh: createMesh(attributes, { position, normal }) };
  },
  display({ outputs }) {
    const made = outputs.mesh;
    return [
      ui.ports(ui.readout(made ? `${made.vertices / 3} triangles` : "—"), { output: "mesh" }),
      ui.number("width", { min: 0, step: 1 }),
      ui.number("height", { min: 0, step: 1 }),
    ];
  },
};
