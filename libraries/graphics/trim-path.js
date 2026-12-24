import { choice, gp, input, instruments, number, ui } from "@gemma/core";
import { board, outline, proof, rescale, squareRule, view } from "./board.js";
import { path } from "./path.js";
import { carriage, practice, chevron, clamp, inside, neat, pull, rest, stand } from "./rail.js";
import { tape, trim } from "./tape.js";

const { abs, max, min } = Math;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", keys = ["start", "end", "offset"];
const orders = { turn: "In turn", together: "Together" };
const cut = (path, { start, end, offset }, contours) => trim(path, { start, end, offset, together: contours === "together" });

function railOf(path, contours) {
  const line = contours === "together" && path.contours.length > 1
    ? path.contours.map(contour => tape({ contours: [contour] })).reduce((a, b) => b.length > a.length ? b : a) : tape(path);
  return line.length > 0 && Number.isFinite(line.length) ? line : null;
}

function standing({ ring }, { start, end, offset }) {
  const held = n => ring ? n : max(0, min(1, n));
  return { start: held(start + offset), end: held(end + offset), offset: held((start + end) / 2 + offset) };
}

export default {
  name: "Trim Path",
  description: "Keep the part of a path between two places",
  tags: ["trim", "cut", "reveal", "draw", "write", "line", "stroke", "start", "end", "offset", "section", "dash", "animate"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
    <path d="M1.2 11.5L3.4 10.4M14.6 7.6L16.8 6.5" stroke="#b18cff" stroke-opacity=".5"/>
    <path d="M6 9C7 6.6 8.2 7 9 9S11 11.4 12 9" stroke="#b18cff" stroke-width="2"/>
    <path d="M5.8 3.6H3.6v10.8h2.2M12.2 3.6h2.2v10.8h-2.2" stroke="#ffd27a" stroke-linejoin="round"/>
  </svg>`,
  inputs: { path: path(), start: input(number(), 0), end: input(number(), 1), offset: input(number(), 0) },
  outputs: { path: path() },
  config: { contours: "turn", square: 100 },
  validate: { contours: choice(...Object.keys(orders)), square: squareRule },
  pixels: false,
  execute({ inputs, config }) {
    if (Object.values(inputs).includes(null)) return null;
    return { path: cut(inputs.path, inputs, config.contours) };
  },
  actions: {
    rescale,
    pull({ config, start: before, inputs, connected, data: { key, size }, dx, dy, shift }) {
      const path = connected.includes("path") ? inputs.path : practice;
      const line = path && railOf(path, before.contours);
      if (!line || !dx && !dy) return {};
      const read = settings => Object.fromEntries(keys.map(key => [key, connected.includes(key) ? inputs[key] : settings[key]]));
      const first = read(before), now = read(config), { scale } = view({ ...sheet, square: before.square });
      if (Object.values(first).includes(null)) return {};
      const by = [dx, dy].map(n => n * size * (shift ? 0.1 : 1)), pixels = line.length * scale;
      const place = pull(line, standing(line, first)[key], standing(line, now)[key], by, scale);
      if (key === "offset") return { offset: rest(place - (first.start + first.end) / 2, pixels, shift) };
      const value = rest(place - first.offset, pixels, shift), other = key === "start" ? "end" : "start", wall = first[other];
      if (connected.includes(other)) return { [key]: value };
      const lap = line.ring ? 1 : Infinity, below = key === "start" ? first.start <= wall : first.end < wall;
      return { [key]: below ? max(neat(wall - lap), min(wall, value)) : min(neat(wall + lap), max(wall, value)) };
    },
  },
  display(context) {
    const { config, ports } = context, path = ports.path.connected ? ports.path.value : practice, size = { ...sheet, square: config.square }, at = view(size);
    const values = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)]));
    const { start, end } = values, kept = path === practice && !Object.values(values).includes(null) ? cut(path, values, config.contours) : context.output("path"), locked = key => ports[key].connected;
    const line = path && !Object.values(values).includes(null) ? railOf(path, config.contours) : null;
    const parts = [], roomy = line && abs(end - start) * line.length * at.scale > 44;
    if (line) {
      const places = standing(line, values), [low, high] = start <= end ? ["start", "end"] : ["end", "start"];
      if (roomy) parts.push({ key: "offset", side: 0, ...stand(line, places.offset, 0, at) });
      parts.push({ key: low, side: 1, ...stand(line, places[low], 1, at) }, { key: high, side: -1, ...stand(line, places[high], -1, at) });
    }
    const shown = parts.filter(({ place }) => inside(place, sheet));

    const face = board({ ...size, keys: "rescale" }, p => {
      if (!path) return p.text(sheet.width / 2, sheet.height / 2 + 5, instruments.lacking(ports, ["path"]), "#6d7b80", 14);
      if (path === practice) proof(p);
      outline(p, path, at, sheet, accent, { trace: true });
      outline(p, kept, at, sheet, accent);
      for (const { key, side, place, along: [ux, uy] } of shown) {
        if (side) clamp(p, place, [side * ux, side * uy], locked(key));
        else {
          const ink = carriage(p, place, [ux, uy], locked(key));
          for (const along of [-3, 3]) chevron(p, place, [ux, uy], along, ink);
        }
      }
    }, shown.filter(({ key }) => !locked(key)).map(({ key, side, place: [x, y], along: [ux, uy] }) => {
      const wide = 26, out = roomy ? 0 : 9 * side;
      return gp.div().id(key).absolute().left(x - out * ux - wide / 2).top(y - out * uy - wide / 2).size(wide)
        .cursor("grab").onDrag(ui.action("pull", { key, size: wide }));
    }));

    const range = line?.ring ? {} : { min: 0, max: 1 }, percent = { width: sheet.width, format: "percentage" };
    return [
      ui.ports(face, { input: "path", output: "path" }),
      ui.column([
        instruments.scaleField(context, "start", { ...percent, ...range, span: [0, 1] }),
        instruments.scaleField(context, "end", { ...percent, ...range, span: [0, 1] }),
        instruments.scaleField(context, "offset", { ...percent, pitch: 0.05 }),
      ], { gap: "joined" }),
      ...path?.contours.length > 1 ? [ui.select("contours", {
        options: Object.keys(orders), labels: Object.values(orders), label: "Contours", color: instruments.amber, wrap: false,
      })] : [],
    ];
  },
};
