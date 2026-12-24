import { input, instruments, number, transform, ui } from "@gemma/core";
import { locate, pose } from "./attachment.js";
import { previewBox } from "./primitives.js";
import { Surface } from "./surface.js";
import { actions, solid, width } from "./surface-view.js";
import { home } from "./viewer.js";

const height = 230;

function spotted(faces, spot, fault) {
  const name = faces?.find(({ id }) => id === spot?.face)?.name;
  return ui.fixed(width, 28, instruments.face(width, 28, p => {
    p.well(0, 0, width, 28);
    if (fault || !spot) return p.text(10, 18.6, fault ?? "—", fault ? instruments.amber : instruments.dim, 13, "start", width - 20);
    p.text(10, 18.6, name, instruments.mint, 13, "start", 66);
    [["U", spot.u, 100], ["V", spot.v, 200]].forEach(([letter, value, x]) => {
      p.text(x, 18.6, letter, instruments.low, 12, "start");
      p.number(value, { x: x + 12, y: 14, width: 76, size: 15, digits: 4 });
    });
  }));
}

export default {
  name: "Attach to Surface",
  description: "A transform that sits on a face of a mesh",
  tags: ["surface", "face", "pin", "anchor", "place", "stick", "label", "normal", "uv", "mesh", "cube", "3d", "transform", "scene"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.6 9.6 1.8 11.7 9 15.8l7.2-4.1-3.8-2.1"/><path d="M9 11.8C6.6 9 5.4 7.4 5.4 5.6a3.6 3.6 0 0 1 7.2 0C12.6 7.4 11.4 9 9 11.8Z"/><circle cx="9" cy="5.5" r=".9" fill="currentColor"/>
  </svg>`,
  inputs: { mesh: Surface, face: input(number(), 0), u: input(number(), 0.5), v: input(number(), 0.5), angle: input(number(), 0) },
  outputs: { transform: transform(3) },
  config: { view: home },
  validate: { view: v => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) && Math.abs(v[1]) <= 90 },
  execute({ inputs }) {
    if (Object.values(inputs).includes(null)) return null;
    const { mesh, angle } = inputs, spot = locate(mesh.faces, inputs);
    return { transform: spot && pose(mesh, spot, angle) };
  },
  actions: actions(height),
  display(context) {
    const { config, ports } = context, read = key => instruments.sample(context, key), locked = key => ports[key].connected;
    const preview = !locked("mesh"), mesh = preview ? previewBox() : ports.mesh.value;
    const [face, u, v, angle] = ["face", "u", "v", "angle"].map(read), known = mesh && ![face, u, v].includes(null);
    const spot = known ? locate(mesh.faces, { face, u, v }) : null;
    const placed = !preview ? context.output("transform") : spot && angle !== null ? pose(mesh, spot, angle) : null;
    const fault = !known ? undefined : !spot ? "No face " + face : spot.lost ? "Off the surface" : placed || angle === null ? undefined : "Not on the mesh";
    const setting = (key, options) => instruments.scaleField(context, key, { width, ...options });
    return [
      ui.ports(solid({
        mesh, view: config.view, height, placed, preview,
        held: locked("u") && locked("v"), fixed: locked("angle"), note: instruments.lacking(ports, ["mesh"]) ?? "—",
      }), { input: "mesh" }),
      ui.ports(spotted(mesh?.faces, spot, fault), { output: "transform" }),
      ui.column([
        setting("face", { format: "integer" }),
        setting("u", { step: 0.01, span: [0, 1] }),
        setting("v", { step: 0.01, span: [0, 1] }),
        setting("angle", { unit: "°", step: 1, pitch: 5 }),
      ], { gap: "joined" }),
    ];
  },
};
