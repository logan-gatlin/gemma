import { gp, input, instruments, number, transform, ui, vector } from "@gemma/core";
import { board, outline, rescale, squareRule, view } from "./board.js";
import { path } from "./knots.js";
import { carriage, practice, inside, neat, pull, stand } from "./rail.js";
import { tape } from "./tape.js";

const { abs, atan2, floor } = Math, { axisInk, axisGlow } = instruments;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", row = instruments.jack;

function survey(path, at) {
  const line = tape(path), { length } = line;
  if (!Number.isFinite(length)) return { place: null, length: null, fault: "Too large" };
  return { line, length, place: at === null ? null : line.at(at * length) };
}

const frame = ({ position, tangent, normal }) => tangent && { x: tangent, y: normal, origin: position };

function arrow({ draw, line }, [x, y], [ux, uy], length, color) {
  const point = (along, aside) => `${x + along * ux - aside * uy} ${y + along * uy + aside * ux}`, neck = length - 6;
  line(x, y, x + neck * ux, y + neck * uy, color, 2.4);
  draw.path(`M${point(length, 0)}L${point(length - 9, 4.6)}L${point(length - 9, -4.6)}Z`, { fill: color });
}

function crowd(p, transforms, to) {
  const spots = transforms.map(({ origin, x: [x, y] }) => ({ at: to.at(origin), way: [x, -y] })).filter(({ at }) => inside(at, sheet));
  const apart = spots.slice(1).map(({ at: [x, y] }, i) => Math.hypot(x - spots[i].at[0], y - spots[i].at[1])).sort((a, b) => a - b);
  const few = !(apart[floor(apart.length / 2)] < 20), r = few ? 3.6 : 2;
  if (few) for (const { at, way: [ux, uy] } of spots) {
    arrow(p, at, [uy, -ux], 17, axisInk[1]);
    arrow(p, at, [ux, uy], 17, axisInk[0]);
  }
  p.draw.path(spots.map(({ at: [x, y] }) => `M${x - r} ${y}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1${-2 * r} 0Z`).join(""), { fill: "#0f1416" });
}

const lines = ["transform", "position", "tangent", "normal", "distance", "length"];
const inks = { tangent: axisGlow[0], normal: axisGlow[1] };
function register(results, fault) {
  const { dim, mint } = instruments, width = sheet.width, names = lines, right = width - 12;
  const panel = instruments.face(width, names.length * row, p => {
    p.well(0, 0, width, p.height);
    p.path(names.slice(1).map((_, i) => `M10 ${(i + 1) * row}H${width - 10}`).join(""), instruments.grid, 1);
    names.forEach((name, i) => {
      const y = (i + 0.5) * row, value = results[name];
      if (inks[name]) arrow(p, [12, y], [1, 0], 18, inks[name]);
      const say = (text, color = mint) => p.text(right, y + 5, text, color, 14, "end", width - 60);
      if (value === null) return say(fault && !i ? fault : "—", fault && !i ? instruments.amber : dim);
      if (typeof value === "number") return p.number(value, { x: 12, y, width: right - 12, size: 15, digits: 9 });
      if (value.origin) return [...value.origin, atan2(value.x[1], value.x[0]) * 180 / Math.PI].forEach((n, i) =>
        p.number(abs(n) < 1e-9 ? 0 : n, { x: 12 + i * 82, y, width: i < 2 ? 70 : right - 176, label: "XY∠"[i], size: 13, digits: 4, unit: i < 2 ? "" : "°" }));
      const trace = 1e-13 * (name === "position" ? results.length : 1);
      value.forEach((n, axis) => p.number(abs(n) < trace ? 0 : n, { x: 82 + axis * 88, y, width: 82, label: "XY"[axis], size: 15, digits: 6 }));
    });
  });
  return names.reduce((part, output, i) => ui.ports(part, { output, at: (i + 0.5) / names.length }), ui.fixed(width, names.length * row, panel));
}

export default {
  name: "Point on Path",
  description: "Find a place on a path and which way it runs there",
  tags: ["sample path", "curve", "along path", "follow", "motion", "position", "tangent", "normal", "direction", "distance", "length", "arrow", "measure"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 14.5C2.5 9.5 5.5 9.5 8 9.5S15.5 9 15.5 3.5" stroke="#b18cff"/>
    <path d="M8 9.5V3.4M6.2 5.2L8 3.4l1.8 1.8" stroke="#ffd27a"/><circle cx="8" cy="9.5" r="2" fill="#ffd27a"/>
  </svg>`,
  inputs: {
    path: [path(), "The path to follow."],
    progress: input(number(), 0.5, "How far along the path to go, from 0 to 1."),
  },
  outputs: {
    position: [vector(2), "The place reached on the path."],
    tangent: [vector(2), "The direction the path runs there."],
    normal: [vector(2), "The direction straight away from the path there."],
    transform: [transform(2), "The place and direction together, to put something on the path."],
    distance: [number(), "How far that is from the start, along the path."],
    length: [number(), "How long the whole path is."],
  },
  config: { square: 100 },
  view: ["square"],
  validate: { square: squareRule },
  pixels: false,
  all: ["transform"],
  execute({ inputs: { path, progress } }) {
    if (path === null) return null;
    const { place, length } = survey(path, progress);
    const { position = null, tangent = null, normal = null, distance = null } = place ?? {};
    return { position, tangent, normal, transform: place && frame(place), distance, length };
  },
  actions: {
    rescale,
    ride({ config, start, inputs, connected, dx, dy, settled }) {
      const path = connected.includes("path") ? inputs.path : practice;
      const { line, length } = path ? survey(path, null) : {};
      if (!length || !dx && !dy) return {};
      const { scale } = view({ ...sheet, square: start.square });
      const at = settled(pull(line, start.progress, config.progress, [dx, dy], scale), 1 / (length * scale), 1);
      return { progress: at < 0 || at > 1 ? neat(at - floor(at)) : at };
    },
  },
  display(context) {
    const { config, ports, output } = context, path = ports.path.connected ? ports.path.value : practice, at = instruments.sample(context, "progress");
    const size = { ...sheet, square: config.square }, to = view(size), wired = ports.progress.connected;
    const { line, place, length, fault } = path ? survey(path, at) : {};
    const spot = length > 0 && place && stand(line, at, 0, to), shown = spot && inside(spot.place, sheet);

    const face = board({ ...size, keys: "rescale", note: !path && "—" }, p => {
      outline(p, path, to, sheet, accent, { trace: true });
      if (place && line) outline(p, line.slice(0, place.distance), to, sheet, accent);
      const others = output.all("transform").filter((transform, i) => transform && i !== context.item);
      if (others.length) crowd(p, others, to);
      if (path === practice) p.veil({ ground: instruments.paper });
      if (!shown) return;
      const { place: at, along: [ux, uy] } = spot, ink = carriage(p, at, [ux, uy], wired);
      arrow(p, at, [uy, -ux], 36, axisInk[1]);
      arrow(p, at, [ux, uy], 36, axisInk[0]);
      p.draw.circle(...at, 3.4, { fill: "#0f1416" });
      p.draw.circle(...at, 2.2, { fill: ink });
    }, wired || !shown ? [] : [gp.div().id("carriage").absolute().left(spot.place[0] - 13).top(spot.place[1] - 13).size(26)
      .cursor("grab").onDrag(ui.action("ride"))]);

    const results = Object.fromEntries(lines.map(name => [name, output(name)]));
    return [
      ui.ports(face, { input: "path" }),
      ui.number("progress", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      register(results, fault),
    ];
  },
};
