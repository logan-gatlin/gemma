import { input, output, plural, ui } from "@gemma/core";
import { onlyDots } from "./dots.js";
import { materialShape, objectShape, placement, solid } from "./shapes.js";

export default {
  name: "Object",
  description: "Keep a mesh, dots or lines, their transform and their material together in a scene",
  tags: ["geometry", "transform", "render", "scene", "3d", "material"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M9 1 16 5V13L9 17 2 13V5ZM2 5 9 9 16 5M9 9V17"/>
  </svg>`,
  inputs: {
    geometry: input(solid, null, "The mesh, dots or lines to show."),
    transform: input(placement, null, "Where it stands, how it is turned and how large it is.", { role: "optional" }),
    material: input(materialShape, null, "How its surface looks.", { role: "optional" }),
  },
  outputs: { object: output(objectShape, "The object, for Render.") },
  pixels: false,
  execute({ inputs, connected }) {
    const { geometry: mesh, transform, material } = inputs;
    if (!mesh || connected.some(key => inputs[key] == null)) return null;
    return { object: { geometry: mesh.points && !mesh.links ? onlyDots(mesh) : mesh, ...(transform && { placement: transform }), ...(material && { material }) } };
  },
  display({ ports }) {
    const row = (key, print, output) => ui.ports(ui.readout(ports[key].value && print(ports[key].value)), { input: key, ...output });
    return [
      row("geometry", ({ vertices, length, links }) => links ? "Lines" : vertices === undefined ? plural(length, "dot") : plural(vertices / 3, "triangle")),
      row("transform", ({ origin }) => origin.map(n => +n.toFixed(2)).join("   "), { output: "object" }),
      row("material", ({ image }) => image ? "Textured" : "Tinted"),
    ];
  },
};
