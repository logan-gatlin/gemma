import { filled, input, instruments, node, number, output, transform, ui, type Mesh } from "@gemma/core";
import { locate, pose, type Faces, type Seat } from "./attachment.ts";
import { angles, home } from "./orbit.ts";
import { previewBox } from "./primitives.ts";
import { Surface } from "./surface.ts";
import { actions, solid, width } from "./surface-view.ts";

const height = 230;

function standing(mesh: Mesh, spot: Seat | null, face: number, rotation: number) {
  const transform = spot && pose(mesh, spot, rotation);
  if (!transform) throw spot ? "This place is off the surface" : `This mesh has no face ${face}`;
  return { transform };
}

function spotted(faces: Faces | undefined, spot: Seat | null, fault: string | null | undefined) {
  const name = faces?.find(({ id }) => id === spot?.face)?.name ?? "—";
  return instruments.screen(28, p => {
    if (fault || !spot) return p.text(fault ?? "—", 10, 18.6, fault ? instruments.red : instruments.dim, 13, "start", width - 20);
    p.text(name, 10, 18.6, instruments.mint, 13, "start", 66);
    ([["Across", spot.u, 100], ["Up", spot.v, 200]] as const).forEach(([letter, value, x]) => {
      p.number(value, { x, y: 14, width: 88, label: letter, format: "percentage", size: 15, digits: 4 });
    });
  }, width);
}

export default node({
  name: "Attach to Surface",
  description: "A transform that sits on a face of a mesh",
  tags: ["face", "surface", "pin", "place", "normal", "stick", "label", "uv", "mesh", "anchor", "cube", "3d", "transform", "scene"],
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
    if (!filled(inputs)) return null;
    const { mesh, face, across, up, rotation } = inputs, spot = locate(mesh.faces, { face, u: across, v: up });
    return standing(mesh, spot, face, rotation);
  },
  actions: actions(height),
  display(context) {
    const { config, ports, error } = context, locked = (key: keyof typeof ports) => ports[key].connected;
    const preview = !locked("mesh"), mesh = preview ? previewBox() : ports.mesh.value;
    const { face, across: u, up: v, rotation } = instruments.samples(context, ["face", "across", "up", "rotation"]), spot = mesh && locate(mesh.faces, { face, u, v });
    const tried = !preview ? { transform: context.outputs.transform, fault: error }
      : mesh && face !== null && u !== null && v !== null && rotation !== null ? instruments.attempt(() => standing(mesh, spot, face, rotation)) : {};
    const placed = "transform" in tried ? tried.transform : null, fault = "fault" in tried ? tried.fault : null;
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
});
