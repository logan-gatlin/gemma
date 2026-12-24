import { choice, input, instruments, number, role, ui, variadic } from "@gemma/core";
import { drawing, ellipse, polygon } from "@gemma/graphics";
import { locate, Pieces, pieces, spread } from "./attachment.js";
import { actions, mat } from "./net-view.js";
import { previewBox } from "./primitives.js";
import { plural } from "./rows.js";
import { kept } from "./solids.js";
import { Surface } from "./surface.js";
import { actions as sights, solid, width } from "./surface-view.js";
import { net, unfold } from "./unfolding.js";
import { home } from "./viewer.js";

const low = 203;
const layers = values => Object.keys(values).filter(name => /^drawing\d+$/.test(name));
const sticker = { layers: [
  { path: { contours: [ellipse({ width: 380, height: 380 })] }, fill: [1, 0.42, 0.2, 1] },
  { path: { contours: [polygon({ width: 230, height: 230, sides: 3 })] }, fill: [1, 0.93, 0.6, 1] },
] };

const wrapped = kept((faces, face, u, v, angle, scale, unit, sheet, ...drawings) => {
  const spot = locate(faces, { face, u, v }), cuts = spot && spread(faces, drawings, spot, { angle, scale: scale / unit });
  return spot && { pieces: pieces(faces, cuts), net: net(faces, cuts, { unit, bare: sheet === "Clear" }) };
});

const words = (text, color) => ui.fixed(width, 28, instruments.face(width, 28, p => {
  p.well(0, 0, width, 28);
  p.text(10, 18.6, text ?? "—", text ? color : instruments.dim, 13, "start", width - 20);
}));
function covered(faces, pieces) {
  if (!pieces) return words();
  const names = pieces.map(({ face }) => faces?.find(({ id }) => id === face)?.name).filter(name => name !== undefined);
  return names.length ? words(plural(names.length, "piece") + ": " + names.join(", "), instruments.mint) : words("None", instruments.low);
}
const sized = (faces, unit) => faces?.length ? words("Drawing, " + unfold(faces).size
  .map(n => instruments.formatNumber("default", n * unit, { compact: true }).text).join(" × ") + " px", instruments.mint) : words();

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
    mesh: Surface,
    drawing: role("optional", variadic(drawing())),
    face: input(number(), 0),
    u: input(number(), 0.5),
    v: input(number(), 0.5),
    angle: input(number(), 0),
    scale: input(number(), 1),
    unit: input(number(), 300),
  },
  outputs: { pieces: Pieces, net: drawing() },
  labels: { outputs: { pieces: "Drawing pieces", net: "Flat net" } },
  config: { sheet: "Paper", view: home },
  validate: {
    sheet: choice("Paper", "Clear"),
    view: v => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) && Math.abs(v[1]) <= 90,
  },
  execute({ inputs, config }) {
    const { mesh, face, u, v, angle, scale, unit } = inputs;
    if ([mesh, face, u, v, angle, scale, unit].includes(null)) return null;
    return wrapped(mesh.faces, face, u, v, angle, scale, Math.max(1, unit), config.sheet, ...layers(inputs).map(name => inputs[name]).filter(Boolean));
  },
  actions: { ...actions, look: sights(low).look },
  display(context) {
    const { config, ports } = context, read = key => instruments.sample(context, key), locked = key => ports[key].connected;
    const preview = !locked("mesh"), mesh = preview ? previewBox() : ports.mesh.value, names = layers(ports);
    const [face, u, v, angle, scale] = ["face", "u", "v", "angle", "scale"].map(read), unit = Math.max(1, read("unit") ?? 1);
    const spot = mesh && ![face, u, v].includes(null) ? locate(mesh.faces, { face, u, v }) : null, cut = context.output("pieces");
    const given = names.map(name => ports[name].value).filter(Boolean), shown = !preview ? { pieces: cut, net: context.output("net") }
      : spot && angle !== null && scale !== null && wrapped(mesh.faces, face, u, v, angle, scale, unit, config.sheet, ...given.length ? given : [sticker]);
    const setting = (key, options) => instruments.scaleField(context, key, { width, ...options });
    const jacks = ["mesh", ...names, "drawing"], note = instruments.lacking(ports, ["mesh"]) ?? "—";
    const missing = mesh && !spot && ![face, u, v].includes(null) && "No face " + face;
    return [ui.row([
      ui.column([
        instruments.mount(solid({ mesh, view: config.view, height: Math.max(low, 35 * jacks.length - 7), pieces: shown?.pieces, note }),
          Object.fromEntries(jacks.map((input, i) => [input, 14 + 35 * i]))),
        ui.column([
          setting("face", { format: "integer" }),
          setting("u", { step: 0.01, span: [0, 1] }),
          setting("v", { step: 0.01, span: [0, 1] }),
          setting("angle", { unit: "°", step: 1, pitch: 5 }),
          setting("scale", { format: "percentage", pitch: 0.1 }),
          setting("unit", { unit: "px", min: 1, step: 10, pitch: 10 }),
        ], { gap: "joined" }),
      ], { gap: "section" }),
      ui.column([
        mat({
          preview, mesh, spot, angle, net: shown?.net, unit, bare: config.sheet === "Clear",
          held: locked("u") && locked("v"), fixed: locked("angle"), note,
        }),
        ui.column([
          ui.ports(missing ? words(missing, instruments.amber) : covered(mesh?.faces, cut), { output: "pieces" }),
          ui.ports(sized(mesh?.faces, unit), { output: "net" }),
          instruments.bank("sheet", ["Paper", "Clear"], { label: "Backing" }),
        ]),
      ], { gap: "section" }),
    ], { gap: "section", align: "start" })];
  },
};
