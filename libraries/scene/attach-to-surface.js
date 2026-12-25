import { input, instruments, number, output, transform, ui } from "@gemma/core";
import { locate, pose } from "./attachment.js";
import { angles, home } from "./orbit.js";
import { previewBox } from "./primitives.js";
import { Surface } from "./surface.js";
import { actions, solid, width } from "./surface-view.js";

const height = 230;

function standing(mesh, spot, face, rotation) {
  const transform = spot && pose(mesh, spot, rotation);
  if (!transform) throw spot ? "This place is off the surface" : `This mesh has no face ${face}`;
  return { transform };
}

function spotted(faces, spot, fault) {
  const name = faces?.find(({ id }) => id === spot?.face)?.name;
  return instruments.screen(28, p => {
    if (fault || !spot) return p.text(10, 18.6, fault ?? "—", fault ? instruments.red : instruments.dim, 13, "start", width - 20);
    p.text(10, 18.6, name, instruments.mint, 13, "start", 66);
    [["Across", spot.u, 100], ["Up", spot.v, 200]].forEach(([letter, value, x]) => {
      p.number(value, { x, y: 14, width: 88, label: letter, format: "percentage", size: 15, digits: 4 });
    });
  }, width);
}

export default {
  name: "Attach to Surface",
  description: "A transform that sits on a face of a mesh",
  tags: ["surface", "face", "pin", "anchor", "place", "stick", "label", "normal", "uv", "mesh", "cube", "3d", "transform", "scene"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.6 9.6 1.8 11.7 9 15.8l7.2-4.1-3.8-2.1"/><path d="M9 11.8C6.6 9 5.4 7.4 5.4 5.6a3.6 3.6 0 0 1 7.2 0C12.6 7.4 11.4 9 9 11.8Z"/><circle cx="9" cy="5.5" r=".9" fill="currentColor"/>
  </svg>`,
  inputs: {
    mesh: input(Surface, null, "The mesh to sit on."),
    face: input(number(), 0, "Which face to sit on, by its number."),
    across: input(number(), 0.5, "How far across the face it sits, from 0 to 1."),
    up: input(number(), 0.5, "How far up the face it sits, from 0 to 1."),
    rotation: input(number(), 0, "How far it is turned on the face, in degrees."),
  },
  outputs: { transform: output(transform(3), "The place and direction on the face, to put something there.") },
  config: { view: home },
  view: ["view"],
  validate: { view: angles },
  execute({ inputs }) {
    if (Object.values(inputs).includes(null)) return null;
    const { mesh, face, across, up, rotation } = inputs, spot = locate(mesh.faces, { face, u: across, v: up });
    return standing(mesh, spot, face, rotation);
  },
  actions: actions(height),
  display(context) {
    const { config, ports, error } = context, read = key => instruments.sample(context, key), locked = key => ports[key].connected;
    const preview = !locked("mesh"), mesh = preview ? previewBox() : ports.mesh.value;
    const [face, u, v, rotation] = ["face", "across", "up", "rotation"].map(read), known = mesh && ![face, u, v].includes(null);
    const spot = known ? locate(mesh.faces, { face, u, v }) : null;
    const { transform: placed, fault } = !preview ? { transform: context.output("transform"), fault: error }
      : known && rotation !== null ? instruments.attempt(() => standing(mesh, spot, face, rotation)) : {};
    return [
      ui.ports(solid({
        mesh, view: config.view, height, placed, preview, chosen: spot?.face,
        held: locked("across") && locked("up"), fixed: locked("rotation"),
      }), { input: "mesh" }),
      ui.ports(spotted(mesh?.faces, spot, fault), { output: "transform" }),
      ui.number("face", { format: "integer" }),
      ui.number("across", { format: "percentage", span: [0, 1] }),
      ui.number("up", { format: "percentage", span: [0, 1] }),
      ui.number("rotation", { unit: "°", step: 1 }),
    ];
  },
};
