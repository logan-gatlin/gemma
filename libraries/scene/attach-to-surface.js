import { array, choice, input, instruments, number, role, transform, ui, variadic, vector } from "@gemma/core";
import { drawing } from "@gemma/graphics";
import { actions, folded, flat, home, mat, place, readings, recall, touched } from "./attach-views.js";
import { locate, Pieces, pieces, pose, spread } from "./attachment.js";
import { previewBox } from "./primitives.js";
import { Face, Surface } from "./surface.js";
import { net } from "./unfolding.js";

const layers = values => Object.keys(values).filter(name => /^drawing\d+$/.test(name));

const recent = [];
function artwork(faces, drawings, { face, u, v, angle, scale, unit, sheet }) {
  const key = [faces, face, u, v, angle, scale, unit, sheet, ...drawings];
  const found = recent.findIndex(entry => entry.key.length === key.length && entry.key.every((part, i) => Object.is(part, key[i])));
  const build = () => {
    const cuts = spread(faces, drawings, locate(faces, { face, u, v }), { angle, scale: scale / unit });
    return { pieces: pieces(faces, cuts), net: net(faces, cuts, { unit, bare: sheet === "Clear" }) };
  };
  const entry = found < 0 ? { key, result: build() } : recent.splice(found, 1)[0];
  recent.unshift(entry);
  recent.length = Math.min(recent.length, 16);
  return entry.result;
}

export default {
  name: "Attach to Surface",
  description: "Pin artwork to a face of a mesh, cut it where the faces meet and carry a transform along",
  tags: ["surface", "face", "pin", "anchor", "sticker", "decal", "label", "uv", "wrap", "fold", "unfold", "net", "seam",
    "clip", "cube", "3d", "2d", "transform", "scene"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.6 9.6 1.8 11.7 9 15.8l7.2-4.1-3.8-2.1"/><path d="M9 11.8C6.6 9 5.4 7.4 5.4 5.6a3.6 3.6 0 0 1 7.2 0C12.6 7.4 11.4 9 9 11.8Z"/><circle cx="9" cy="5.5" r=".9" fill="currentColor"/>
  </svg>`,
  inputs: {
    mesh: Surface,
    faces: array(Face),
    drawing: role("optional", variadic(drawing())),
    face: input(number(), 0),
    u: input(number(), 0.5),
    v: input(number(), 0.5),
    angle: input(number(), 0),
    scale: input(number(), 1),
    unit: input(number(), 300),
  },
  outputs: { transform: transform(3), position: vector(3), pieces: Pieces, net: drawing() },
  labels: { outputs: { pieces: "Drawing pieces", net: "Flat net" } },
  config: { sheet: "Paper", view: home },
  validate: {
    sheet: choice("Paper", "Clear"),
    view: v => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) && Math.abs(v[1]) <= 90,
  },
  execute({ inputs, config }) {
    const { mesh, faces, face, u, v, angle, scale, unit } = inputs;
    if ([faces, face, u, v, angle].includes(null)) return null;
    const spot = locate(faces, { face, u, v });
    if (!spot) return null;
    const placed = mesh && pose(mesh, spot, angle);
    const drawings = layers(inputs).map(name => inputs[name]).filter(value => value !== null);
    return {
      transform: placed, position: placed && placed.origin,
      ...(scale === null || unit === null ? { pieces: null, net: null }
        : artwork(faces, drawings, { face, u, v, angle, scale, unit: Math.max(1, unit), sheet: config.sheet })),
    };
  },
  actions,
  display(context) {
    const { config, ports } = context, read = key => instruments.sample(context, key), locked = key => ports[key].connected;
    const lacking = (...keys) => instruments.lacking(ports, keys);
    const preview = !locked("mesh") && !locked("faces");
    const { mesh, faces } = preview ? previewBox() : { mesh: ports.mesh.value, faces: recall(ports.faces.value) };
    const [face, u, v, angle] = ["face", "u", "v", "angle"].map(read), unit = Math.max(1, read("unit") ?? 1), known = !!faces?.length && ![face, u, v].includes(null);
    const spot = known ? locate(faces, { face, u, v }) : null, names = layers(ports);
    const cut = context.output("pieces"), placed = context.output("transform");
    const fault = preview || !known ? undefined : !spot ? "No face " + face : spot.lost ? "Off the surface"
      : lacking("mesh") ?? (placed || angle === null ? undefined : "Not on the mesh");
    const pin = preview && spot && angle !== null ? pose(mesh, spot, angle) : null;
    const setting = (key, options) => instruments.scaleField(context, key, { width: 264, ...options });
    const jacks = ["mesh", "faces", ...names, "drawing"];
    const view = folded({ mesh, faces, placed: pin ?? placed, pieces: cut,
      view: config.view, rows: Math.max(4, jacks.length), note: lacking("mesh", "faces") ?? "—" });
    return [ui.row([
      ui.column([
        instruments.mount(view, Object.fromEntries(jacks.map((input, i) => [input, 14 + 35 * i]))),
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
          preview, faces, spot, angle, net: context.output("net"), unit, bare: config.sheet === "Clear",
          held: locked("u") && locked("v"), fixed: locked("angle"), note: lacking("faces") ?? "—",
        }),
        ui.column([
          ui.ports(place(faces, preview ? null : spot, fault), { output: "transform" }),
          ui.ports(readings(["X", "Y", "Z"], placed?.origin), { output: "position" }),
          ui.ports(touched(faces, cut), { output: "pieces" }),
          ui.ports(flat(faces, unit), { output: "net" }),
          instruments.bank("sheet", ["Paper", "Clear"], { label: "Backing" }),
        ]),
      ], { gap: "section" }),
    ], { gap: "section", align: "start" })];
  },
};
