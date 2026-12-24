import { role, ui } from "@gemma/core";
import { coating, geometry, objectShape, placement } from "./material.js";
import { name, reading } from "./rows.js";

export default {
  name: "Object",
  description: "Keep a mesh, its transform and its material together in a scene",
  tags: ["geometry", "transform", "render", "scene", "3d", "material"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M9 1 16 5V13L9 17 2 13V5ZM2 5 9 9 16 5M9 9V17"/>
  </svg>`,
  inputs: { mesh: geometry, transform: role("optional", placement), material: role("optional", coating) },
  outputs: { object: objectShape },
  pixels: false,
  execute({ inputs, connected }) {
    const { mesh, transform, material } = inputs;
    if (!mesh || connected.some(key => inputs[key] == null)) return null;
    return { object: { geometry: mesh, ...(transform && { placement: transform }), ...(material && { material }) } };
  },
  display({ ports }) {
    const { mesh, transform, material } = ports;
    const row = (key, title, text) => ui.ports(ui.row([name(title), reading(152, text, !!ports[key].value)]),
      { input: key, ...(key === "transform" && { output: "object" }) });
    return [
      row("mesh", "Mesh", mesh.value ? mesh.value.vertices / 3 + " triangles" : "No mesh"),
      row("transform", "Pose", transform.value ? transform.value.origin.map(n => +n.toFixed(2)).join("   ") : "Origin"),
      row("material", "Surface", material.value ? material.value.image ? "Textured" : "Tinted" : "Scene"),
    ];
  },
};
