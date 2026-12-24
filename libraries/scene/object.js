import { instruments, role, ui } from "@gemma/core";
import { materialShape, geometry, objectShape, placement } from "./shapes.js";
import { reading } from "./rows.js";

export default {
  name: "Object",
  description: "Keep a mesh, its transform and its material together in a scene",
  tags: ["geometry", "transform", "render", "scene", "3d", "material"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M9 1 16 5V13L9 17 2 13V5ZM2 5 9 9 16 5M9 9V17"/>
  </svg>`,
  inputs: { mesh: geometry, transform: role("optional", placement), material: role("optional", materialShape) },
  outputs: { object: objectShape },
  pixels: false,
  execute({ inputs, connected }) {
    const { mesh, transform, material } = inputs;
    if (!mesh || connected.some(key => inputs[key] == null)) return null;
    return { object: { geometry: mesh, ...(transform && { placement: transform }), ...(material && { material }) } };
  },
  display({ ports }) {
    const row = (key, print, plain) => {
      const { value } = ports[key], text = value ? print(value) : instruments.lacking(ports, [key]) ?? plain;
      return ui.ports(reading(text, !!value), { input: key, ...(key === "transform" && { output: "object" }) });
    };
    return [
      row("mesh", ({ vertices }) => vertices / 3 + " triangles"),
      row("transform", ({ origin }) => origin.map(n => +n.toFixed(2)).join("   "), "Origin"),
      row("material", ({ image }) => image ? "Textured" : "Tinted", "Scene"),
    ];
  },
};
