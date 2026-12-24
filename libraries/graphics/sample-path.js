import { array, gp, input, instruments, number, transform, ui, union, vector } from "@gemma/core";
import { board, outline, proof, rescale, squareRule, view } from "./board.js";
import { path } from "./path.js";
import { carriage, practice, inside, neat, pull, rest, stand } from "./rail.js";
import { tape } from "./tape.js";

const { abs, atan2, floor, max, min } = Math, { axisInk } = instruments;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", row = 30;
const isList = Array.isArray;

function survey(path, at) {
  const line = tape(path), { length } = line;
  if (!Number.isFinite(length)) return { places: null, length: null, fault: "Too large" };
  return { line, length, places: at === null ? null : [at].flat().map(fraction => line.at(fraction * length)) };
}

const frame = ({ position, tangent, normal }) => tangent && { x: tangent, y: normal, origin: position };

function arrow({ draw, line }, [x, y], [ux, uy], length, color) {
  const point = (along, aside) => `${x + along * ux - aside * uy} ${y + along * uy + aside * ux}`, neck = length - 6;
  line(x, y, x + neck * ux, y + neck * uy, color, 2.4);
  draw.path(`M${point(length, 0)}L${point(length - 9, 4.6)}L${point(length - 9, -4.6)}Z`, { fill: color });
}

function span(numbers, format = "default") {
  const print = n => instruments.formatNumber(format, n, { digits: 6 }).text;
  return print(numbers.reduce((a, b) => min(a, b))) + " to " + print(numbers.reduce((a, b) => max(a, b)));
}

const lines = ["transform", "position", "tangent", "normal", "distance", "length"];
const inks = { tangent: "#ff8f7d", normal: "#74dc9f" };
function register(results, fault) {
  const { low, dim, mint } = instruments, width = sheet.width, names = lines, right = width - 12;
  const panel = instruments.face(width, names.length * row, p => {
    p.well(0, 0, width, p.height);
    p.path(names.slice(1).map((_, i) => `M10 ${(i + 1) * row}H${width - 10}`).join(""), instruments.grid, 1);
    names.forEach((name, i) => {
      const y = (i + 0.5) * row, value = results[name];
      if (inks[name]) arrow(p, [12, y], [1, 0], 18, inks[name]);
      const say = (text, color = mint) => p.text(right, y + 5, text, color, 14, "end", width - 60);
      if (value === null) return say(fault && !i ? fault : "—", fault && !i ? instruments.amber : dim);
      if (typeof value === "number") return p.number(value, { x: 12, y, width: right - 12, size: 15, digits: 9 });
      if (value.origin) return [...value.origin, atan2(value.x[1], value.x[0]) * 180 / Math.PI].forEach((n, i) => {
        const x = 12 + i * 82;
        p.text(x, y + 5, "XY∠"[i], low, 12, "start");
        p.number(abs(n) < 1e-9 ? 0 : n, { x: x + (i < 2 ? 9 : 11), y, width: i < 2 ? 60 : right - x - 11, size: 13, slots: 1, digits: 4, compact: true, unit: i < 2 ? "" : "°" });
      });
      if (typeof value[0] === "number" && name !== "distance") return value.forEach((n, axis) => {
        const x = 82 + axis * 88, trace = 1e-13 * (name === "position" ? results.length : 1);
        p.text(x, y + 5, "XY"[axis], low, 12, "start");
        p.number(abs(n) < trace ? 0 : n, { x: x + 12, y, width: 70, size: 15, digits: 6 });
      });
      if (name === "distance" && value.length) return say(span(value));
      const word = { transform: "transform", position: "place", distance: "distance" }[name] ?? "direction";
      say(`${value.length} ${word}${value.length === 1 ? "" : "s"}`);
    });
  });
  return names.reduce((part, output, i) => ui.ports(part, { output, at: (i + 0.5) / names.length }), ui.fixed(width, names.length * row, panel));
}

export default {
  name: "Sample Path",
  description: "Find a place on a path and which way it runs there",
  tags: ["path", "curve", "along", "follow", "motion", "position", "tangent", "normal", "direction", "distance", "length", "arrow", "measure"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 14.5C2.5 9.5 5.5 9.5 8 9.5S15.5 9 15.5 3.5" stroke="#b18cff"/>
    <path d="M8 9.5V3.4M6.2 5.2L8 3.4l1.8 1.8" stroke="#ffd27a"/><circle cx="8" cy="9.5" r="2" fill="#ffd27a"/>
  </svg>`,
  inputs: { path: path(), at: input(union(number(), array(number())), 0.5) },
  outputs({ shapes: { at }, connected }) {
    const open = connected.includes("at") && at.union;
    const each = shape => open ? union(shape, array(shape)) : at.items ? array(shape, at.length) : shape;
    return {
      position: each(vector(2)), tangent: each(vector(2)), normal: each(vector(2)),
      transform: each(transform(2)), distance: each(number()), length: number(),
    };
  },
  config: { square: 100 },
  validate: { at: at => typeof at === "number", square: squareRule },
  pixels: false,
  execute({ inputs: { path, at } }) {
    if (path === null) return null;
    const { places, length } = survey(path, at);
    const each = read => {
      const values = places?.map(place => place && read(place)) ?? [null];
      return values.includes(null) ? null : isList(at) ? values : values[0];
    };
    return {
      position: each(({ position }) => position), tangent: each(({ tangent }) => tangent), normal: each(({ normal }) => normal),
      transform: each(frame), distance: each(({ distance }) => distance), length,
    };
  },
  actions: {
    rescale,
    ride({ config, start, inputs, connected, data: { size }, dx, dy, shift }) {
      const path = connected.includes("path") ? inputs.path : practice;
      const { line, length } = path ? survey(path, null) : {};
      if (!length || !dx && !dy) return {};
      const { scale } = view({ ...sheet, square: start.square }), by = [dx, dy].map(n => n * size * (shift ? 0.1 : 1));
      const at = rest(pull(line, start.at, config.at, by, scale), length * scale, shift);
      return { at: at < 0 || at > 1 ? neat(at - floor(at)) : at };
    },
  },
  display(context) {
    const { config, ports, output } = context, path = ports.path.connected ? ports.path.value : practice, at = instruments.sample(context, "at");
    const size = { ...sheet, square: config.square }, to = view(size), wired = ports.at.connected;
    const { line, places, length, fault } = path ? survey(path, at) : {}, many = isList(at);
    const stands = length > 0 && places ? [at].flat().map(fraction => stand(line, fraction, 0, to)) : [];
    const shown = stands.filter(({ place }) => inside(place, sheet));

    const face = board({ ...size, keys: "rescale" }, p => {
      if (!path) return p.text(sheet.width / 2, sheet.height / 2 + 5, "No path", "#6d7b80", 14);
      if (path === practice) proof(p);
      outline(p, path, to, sheet, accent, { trace: true });
      if (places && line) outline(p, many ? path : line.slice(0, places[0]?.distance ?? 0), to, sheet, accent);
      if (many) {
        const few = shown.length <= 40;
        for (const { place, along: [ux, uy] } of shown) {
          if (few) arrow(p, place, [uy, -ux], 17, axisInk[1]), arrow(p, place, [ux, uy], 17, axisInk[0]);
          p.draw.circle(...place, few ? 3.6 : 2.4, { fill: "#0f1416" });
        }
        return;
      }
      for (const { place, along: [ux, uy] } of shown) {
        const ink = carriage(p, place, [ux, uy], wired);
        arrow(p, place, [uy, -ux], 36, axisInk[1]);
        arrow(p, place, [ux, uy], 36, axisInk[0]);
        p.draw.circle(...place, 3.4, { fill: "#0f1416" });
        p.draw.circle(...place, 2.2, { fill: ink });
      }
    }, wired ? [] : shown.map(({ place: [x, y] }) => gp.div().id("carriage").absolute().left(x - 13).top(y - 13).size(26)
      .cursor("grab").onDrag(ui.action("ride", { size: 26 }))));

    const results = Object.fromEntries(lines.map(name => [name, output(name)]));
    return [
      ui.ports(face, { input: "path" }),
      many ? ui.ports(ui.labelValue("", at.length ? span(at, "percentage") + " %" : "—"), { input: "at" })
        : instruments.scaleField(context, "at", { width: sheet.width, format: "percentage", min: 0, max: 1, span: [0, 1] }),
      register(results, fault),
    ];
  },
};
