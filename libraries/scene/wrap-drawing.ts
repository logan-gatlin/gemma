import { array, choice, input, instruments, node, number, output, ui, setting, optional } from "@gemma/core";
import { dense, plural } from "@gemma/core/internal.ts";
import { drawing, ellipse, polygon } from "@gemma/graphics";
import { stacked, type Drawing } from "@gemma/graphics/drawing.ts";
import { locate, Pieces, pieces, spread, type Faces } from "./attachment.ts";
import { actions, mat } from "./net-view.ts";
import { viewSetting } from "./orbit.ts";
import { previewBox } from "./primitives.ts";
import { kept } from "./solids.ts";
import { Surface } from "./surface.ts";
import { actions as sights, solid, width } from "./surface-view.ts";
import { net, unfold } from "./unfolding.ts";

const low = 203, least = 0.001;
const sticker: Drawing = { layers: [
  { path: ellipse({ width: 127, height: 127 }), fill: [1, 0.42, 0.2, 1] },
  { path: polygon({ width: 77, height: 77, sides: 3 }), fill: [1, 0.93, 0.6, 1] },
] };

const wrapped = kept((faces: Faces, face: number, u: number, v: number, rotation: number, unit: number, sheet: string, ...drawings: readonly Drawing[]) => {
  const spot = locate(faces, { face, u, v });
  if (!spot) throw `This mesh has no face ${face}`;
  const cuts = spread(faces, drawings, spot, { angle: rotation, scale: 1 / unit });
  return { drawingPieces: pieces(faces, cuts), flatNet: net(faces, cuts, { unit, bare: sheet === "Clear" }) };
});

const words = (text?: string | null, color = instruments.dim) => instruments.screen(28, p =>
  p.text(text ?? "—", 10, 18.6, text ? color : instruments.dim, 13, "start", width - 20), width);
function covered(faces: Faces | undefined, pieces: Pieces | null) {
  if (!pieces) return words();
  const names = pieces.map(({ face }) => faces?.find(({ id }) => id === face)?.name).filter(name => name !== undefined);
  return names.length ? words(plural(names.length, "piece") + ": " + names.join(", "), instruments.mint) : words();
}
const sized = (faces: Faces | null, unit: number) => faces?.length ? words("Drawing, " + unfold(faces).size
  .map(n => instruments.numberText(n * unit, { digits: 6 })).join(" × ") + " px", instruments.mint) : words();

export default node({
  name: "Wrap Drawing",
  description: "Fold drawings around a mesh, as a piece for each face and as a flat net",
  tags: ["face", "surface", "sticker", "decal", "label", "wrap", "fold", "unfold", "net", "seam", "cube", "clip", "cut", "paper", "box", "uv",
    "texture", "mesh", "3d", "2d", "drawing"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/><path d="M5.6 7v4.4L9 13.3l3.4-1.9V7L9 8.8Z" fill="currentColor" stroke="none"/>
  </svg>`,
  settings: { sheet: setting(choice("Paper", "Clear"), "Paper"), view: viewSetting },
  inputs: {
    mesh: input(Surface, null, "The mesh to wrap."),
    drawing: () => input(optional(array(drawing())), null, "A drawing to stick on, from back to front."),
    face: input(number({ step: 1 }), 0, "Which face the drawing is centered on, by its number."),
    across: input(number({ span: [0, 1], unit: "%" }), 0.5, "How far across the face its middle lies, from 0 to 1."),
    up: input(number({ span: [0, 1], unit: "%" }), 0.5, "How far up the face its middle lies, from 0 to 1."),
    rotation: input(number({ unit: "°" }), 0, "How far the drawing is turned, in degrees."),
    scale: input(number({ min: least, step: 0.01 }), 1, "How large the drawing is, where 1 is unchanged."),
  },
  outputs: {
    drawingPieces: output(Pieces, "The part of the drawing on each face."),
    flatNet: output(drawing(), "The mesh unfolded flat with the drawing on it."),
  },
  execute({ mesh, face, across, up, rotation, scale, sheet, drawing }) {
    if (!mesh || face === null || across === null || up === null || rotation === null || scale === null) return null;
    return wrapped(mesh.faces ?? [], face, across, up, rotation, 1 / scale, sheet, ...dense(stacked(Object.values(drawing))));
  },
  actions: { ...actions, look: sights(low).look },
  display(context) {
    const { config, ports, error } = context, locked = (key: "mesh" | "across" | "up" | "rotation") => ports[key].connected;
    const preview = !locked("mesh"), mesh = preview ? previewBox() : ports.mesh.value;
    const { face, across: u, up: v, rotation, scale } = instruments.samples(context, ["face", "across", "up", "rotation", "scale"]), unit = 1 / (scale ?? 1);
    const spot = mesh && locate(mesh.faces ?? [], { face, u, v }), cut = context.outputs.drawingPieces;
    const given = stacked(ports.drawing.map(({ value }) => value)), tried = !preview ? { drawingPieces: cut, flatNet: context.outputs.flatNet }
      : mesh && face !== null && u !== null && v !== null && rotation !== null && scale !== null
        ? instruments.attempt(() => wrapped(mesh.faces ?? [], face, u, v, rotation, unit, config.sheet, ...given.length ? given : [sticker])) : null;
    const jacks = ["mesh", ...ports.drawing.map(({ name }) => name), "drawing"], { jack } = instruments;
    const shown = tried && "flatNet" in tried ? tried : null, fault = error ?? (tried && "fault" in tried ? tried.fault : null);
    return [ui.row([
      ui.column([
        instruments.mount(solid({ preview, mesh, chosen: spot?.face, view: config.view, height: Math.max(low, jack * jacks.length - 7), pieces: shown?.drawingPieces }),
          Object.fromEntries(jacks.map((input, i) => [input, 14 + jack * i]))),
        ui.column([
          ui.number("face"),
          ui.number("across"),
          ui.number("up"),
          ui.number("rotation", { step: 1 }),
          ui.number("scale"),
        ]),
      ], { gap: "section" }),
      ui.column([
        mat({
          preview, mesh, spot, rotation, net: shown?.flatNet, unit, bare: config.sheet === "Clear",
          held: locked("across") && locked("up"), fixed: locked("rotation"),
        }),
        ui.column([
          ui.ports(fault ? words(fault, instruments.red) : covered(mesh?.faces, cut), { output: "drawingPieces" }),
          ui.ports(sized(context.outputs.flatNet && mesh && (mesh.faces ?? []), unit), { output: "flatNet" }),
          ui.select("sheet", { label: "Backing" }),
        ]),
      ], { gap: "section" }),
    ], { gap: "section", align: "start" })];
  },
});
