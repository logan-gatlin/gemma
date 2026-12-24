import { plural, role, ui } from "@gemma/core";
import { onlyDots } from "./dots.js";
import { materialShape, objectShape, placement, solid } from "./shapes.js";
import { reading } from "./rows.js";

export default {
  name: "Object",
  description: "Keep a mesh or dots, their transform and their material together in a scene",
  tags: ["geometry", "transform", "render", "scene", "3d", "material"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M9 1 16 5V13L9 17 2 13V5ZM2 5 9 9 16 5M9 9V17"/>
  </svg>`,
  inputs: { mesh: solid, transform: role("optional", placement), material: role("optional", materialShape) },
  outputs: { object: objectShape },
  labels: { inputs: { mesh: "Mesh or places" } },
  pixels: false,
  execute({ inputs, connected }) {
    const { mesh, transform, material } = inputs;
    if (!mesh || connected.some(key => inputs[key] == null)) return null;
    return { object: { geometry: mesh.mesh ? mesh : onlyDots(mesh), ...(transform && { placement: transform }), ...(material && { material }) } };
  },
  display({ ports }) {
    const row = (key, print, output) => {
      const { value } = ports[key];
      return ui.ports(reading(value ? print(value) : "—", !!value), { input: key, ...output });
    };
    return [
      row("mesh", ({ vertices, length }) => vertices === undefined ? plural(length, "dot") : plural(vertices / 3, "triangle")),
      row("transform", ({ origin }) => origin.map(n => +n.toFixed(2)).join("   "), { output: "object" }),
      row("material", ({ image }) => image ? "Textured" : "Tinted"),
    ];
  },
};
