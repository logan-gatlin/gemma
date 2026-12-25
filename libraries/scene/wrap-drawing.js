import { array, choice, input, instruments, literal, number, numbered, plural, role, ui, union, variadic } from "@gemma/core";
import { drawing, ellipse, polygon } from "@gemma/graphics";
import { locate, Pieces, pieces, spread } from "./attachment.js";
import { actions, mat } from "./net-view.js";
import { angles, home } from "./orbit.js";
import { previewBox } from "./primitives.js";
import { kept } from "./solids.js";
import { Surface } from "./surface.js";
import { actions as sights, solid, width } from "./surface-view.js";
import { net, unfold } from "./unfolding.js";

const low = 203, least = 0.001;
const stacked = lists => lists.flatMap(list => list ?? []).filter(Boolean);
const sticker = { layers: [
  { path: { contours: [ellipse({ width: 127, height: 127 })] }, fill: [1, 0.42, 0.2, 1] },
  { path: { contours: [polygon({ width: 77, height: 77, sides: 3 })] }, fill: [1, 0.93, 0.6, 1] },
] };

const wrapped = kept((faces, face, u, v, rotation, unit, sheet, ...drawings) => {
  const spot = locate(faces, { face, u, v });
  if (!spot) throw `This mesh has no face ${face}`;
  const cuts = spread(faces, drawings, spot, { angle: rotation, scale: 1 / unit });
  return { drawingPieces: pieces(faces, cuts), flatNet: net(faces, cuts, { unit, bare: sheet === "Clear" }) };
});

const words = (text, color) => instruments.screen(28, p =>
  p.text(10, 18.6, text ?? "—", text ? color : instruments.dim, 13, "start", width - 20), width);
function covered(faces, pieces) {
  if (!pieces) return words();
  const names = pieces.map(({ face }) => faces?.find(({ id }) => id === face)?.name).filter(name => name !== undefined);
  return names.length ? words(plural(names.length, "piece") + ": " + names.join(", "), instruments.mint) : words();
}
const sized = (faces, unit) => faces?.length ? words("Drawing, " + unfold(faces).size
  .map(n => instruments.formatNumber("default", n * unit).text).join(" × ") + " px", instruments.mint) : words();

export default {
  name: "Wrap Drawing",
  description: "Fold drawings around a mesh, as a piece for each face and as a flat net",
  tags: ["surface", "face", "sticker", "decal", "label", "wrap", "fold", "unfold", "net", "seam", "clip", "cut", "paper", "box", "cube",
    "uv", "texture", "mesh", "3d", "2d", "drawing"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/><path d="M5.6 7v4.4L9 13.3l3.4-1.9V7L9 8.8Z" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    mesh: [Surface, "The mesh to wrap."],
    drawing: [role("optional", variadic(array(union(drawing(), literal(null))))), "A drawing to stick on, from back to front."],
    face: input(number(), 0, "Which face the drawing is centered on, by its number."),
    across: input(number(), 0.5, "How far across the face its middle lies, from 0 to 1."),
    up: input(number(), 0.5, "How far up the face its middle lies, from 0 to 1."),
    rotation: input(number(), 0, "How far the drawing is turned, in degrees."),
    scale: input(number(), 1, "How large the drawing is, where 1 is unchanged."),
  },
  outputs: {
    drawingPieces: [Pieces, "The part of the drawing on each face."],
    flatNet: [drawing(), "The mesh unfolded flat with the drawing on it."],
  },
  config: { sheet: "Paper", view: home },
  view: ["view"],
  validate: {
    sheet: choice("Paper", "Clear"),
    view: angles,
  },
  execute({ inputs, config }) {
    const { mesh, face, across, up, rotation, scale } = inputs;
    if ([mesh, face, across, up, rotation, scale].includes(null)) return null;
    return wrapped(mesh.faces, face, across, up, rotation, 1 / Math.max(least, scale), config.sheet, ...stacked(numbered(inputs, "drawing").map(name => inputs[name])));
  },
  actions: { ...actions, look: sights(low).look },
  display(context) {
    const { config, ports, error } = context, read = key => instruments.sample(context, key), locked = key => ports[key].connected;
    const preview = !locked("mesh"), mesh = preview ? previewBox() : ports.mesh.value, names = numbered(ports, "drawing");
    const [face, u, v, rotation] = ["face", "across", "up", "rotation"].map(read), scale = read("scale"), unit = 1 / Math.max(least, scale ?? 1);
    const spot = mesh && ![face, u, v].includes(null) ? locate(mesh.faces, { face, u, v }) : null, cut = context.output("drawingPieces");
    const given = stacked(names.map(name => ports[name].value)), shown = !preview ? { drawingPieces: cut, flatNet: context.output("flatNet") }
      : ![face, u, v, rotation, scale].includes(null) && instruments.attempt(() => wrapped(mesh.faces, face, u, v, rotation, unit, config.sheet, ...given.length ? given : [sticker]));
    const jacks = ["mesh", ...names, "drawing"], { jack } = instruments;
    const fault = error ?? shown?.fault;
    return [ui.row([
      ui.column([
        instruments.mount(solid({ preview, mesh, chosen: spot?.face, view: config.view, height: Math.max(low, jack * jacks.length - 7), pieces: shown?.drawingPieces }),
          Object.fromEntries(jacks.map((input, i) => [input, 14 + jack * i]))),
        ui.column([
          ui.number("face", { format: "integer" }),
          ui.number("across", { format: "percentage", span: [0, 1] }),
          ui.number("up", { format: "percentage", span: [0, 1] }),
          ui.number("rotation", { unit: "°", step: 1 }),
          ui.number("scale", { min: least, step: 0.01 }),
        ]),
      ], { gap: "section" }),
      ui.column([
        mat({
          preview, mesh, spot, rotation, net: shown?.flatNet, unit, bare: config.sheet === "Clear",
          held: locked("across") && locked("up"), fixed: locked("rotation"),
        }),
        ui.column([
          ui.ports(fault ? words(fault, instruments.red) : covered(mesh?.faces, cut), { output: "drawingPieces" }),
          ui.ports(sized(context.output("flatNet") && mesh.faces, unit), { output: "flatNet" }),
          ui.select("sheet", { options: ["Paper", "Clear"], label: "Backing" }),
        ]),
      ], { gap: "section" }),
    ], { gap: "section", align: "start" })];
  },
};
