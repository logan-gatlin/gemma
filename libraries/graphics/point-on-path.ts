import { gp, input, instruments, node, number, output, transform, ui, vector, vectors, type Part, type Tools, type Transform, type Vector2, type View } from "@gemma/core";
import { arrow, board, fitted, outline, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { path, type Path } from "./knots.ts";
import { measure } from "./measure.ts";
import { carriage, inside, neat, practice, pull, stand, type Rail } from "./rail.ts";

const { abs, atan2, floor } = Math, { axisInk, axisGlow } = instruments, { plus } = vectors;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", row = instruments.jack;

function survey(path: Path, at: number | null) {
  const line = measure(path), { length } = line;
  if (!Number.isFinite(length)) throw "The path is too large";
  return { line, length, place: at === null ? null : line.at(at * length) };
}

const frame = ({ position, tangent, normal }: NonNullable<ReturnType<ReturnType<typeof measure>["at"]>>) => tangent && normal && { x: tangent, y: normal, origin: position };

function cross(p: Tools, at: Vector2, [x, y]: Vector2, length: number) {
  arrow(p, at, plus(at, [y, -x], length), axisInk[1]);
  arrow(p, at, plus(at, [x, y], length), axisInk[0]);
}

function crowd(p: Tools, transforms: readonly Transform<2>[], to: View) {
  const spots = transforms.map(({ origin, x: [x, y] }) => ({ at: to.at(origin), way: [x, -y] as const })).filter(({ at }) => inside(at, sheet));
  const apart = spots.slice(1).map(({ at: [x, y] }, i) => Math.hypot(x - spots[i].at[0], y - spots[i].at[1])).sort((a, b) => a - b);
  const few = !(apart[floor(apart.length / 2)] < 20), r = few ? 3.6 : 2;
  if (few) for (const { at, way } of spots) cross(p, at, way, 17);
  p.draw.path(spots.map(({ at }) => gp.oval(at, r)).join(""), { fill: "#0f1416" });
}

const lines = ["transform", "position", "tangent", "normal", "distance", "length"] as const;
type Line = typeof lines[number];
const inks: Partial<Record<Line, string>> = { tangent: axisGlow[0], normal: axisGlow[1] };
function register(results: { readonly [K in Line]: number | Vector2 | Transform<2> | null }) {
  const { dim } = instruments, width = sheet.width, names = lines, right = width - 12;
  const panel = instruments.face(width, names.length * row, p => {
    p.well(0, 0, width, p.height);
    p.path(names.slice(1).map((_, i) => `M10 ${(i + 1) * row}H${width - 10}`).join(""), instruments.grid, 1);
    names.forEach((name, i) => {
      const y = (i + 0.5) * row, value = results[name], ink = inks[name];
      if (ink) arrow(p, [12, y], [30, y], ink);
      if (value === null) return p.text("—", right, y + 5, dim, 14, "end");
      if (typeof value === "number") return p.number(value, { x: 12, y, width: right - 12, size: 15, digits: 9 });
      if ("origin" in value) return [...value.origin, atan2(value.x[1], value.x[0]) * 180 / Math.PI].map(n => abs(n) < 1e-9 ? 0 : n).forEach((n, i, peers) =>
        p.number(n, { x: 12 + i * 82, y, width: i < 2 ? 70 : right - 176, label: "XY∠"[i], size: 13, digits: 4, peers, unit: i < 2 ? "" : "°" }));
      const trace = 1e-13 * (name === "position" ? Number(results.length) : 1);
      value.map(n => abs(n) < trace ? 0 : n).forEach((n, axis, peers) => p.number(n, { x: 82 + axis * 88, y, width: 82, label: "XY"[axis], size: 15, digits: 6, peers }));
    });
  });
  return names.reduce((part, output, i) => ui.ports(part, { output, at: (i + 0.5) / names.length }), ui.fixed(width, names.length * row, panel) as Part);
}

export default node({
  name: "Point on Path",
  description: "Find a place on a path and which way it runs there",
  tags: ["sample path", "curve", "along path", "motion", "position", "normal", "direction", "tangent", "distance", "follow", "length", "arrow", "measure"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 14.5C2.5 9.5 5.5 9.5 8 9.5S15.5 9 15.5 3.5" stroke="#b18cff"/>
    <path d="M8 9.5V3.4M6.2 5.2L8 3.4l1.8 1.8" stroke="#ffd27a"/><circle cx="8" cy="9.5" r="2" fill="#ffd27a"/>
  </svg>`,
  inputs: {
    path: input(path(), null, "The path to follow."),
    progress: input(number(), 0.5, "How far along the path to go, from 0 to 1."),
  },
  outputs: {
    position: output(vector(2), "The place reached on the path."),
    tangent: output(vector(2), "The direction the path runs there."),
    normal: output(vector(2), "The direction straight away from the path there."),
    transform: output(transform(2), "The place and direction together, to put something on the path."),
    distance: output(number(), "How far that is from the start, along the path."),
    length: output(number(), "How long the whole path is."),
  },
  types: {} as { data: { ride: { readonly square: number } } },
  config: { square: 100 },
  view: ["square"],
  validate: { square: squareRule },
  execute({ inputs: { path, progress } }) {
    if (path === null) return null;
    const { place, length } = survey(path, progress);
    return {
      position: place && place.position, tangent: place && place.tangent, normal: place && place.normal,
      transform: place && frame(place), distance: place && place.distance, length,
    };
  },
  actions: {
    ride({ config, start, connected, data: { square }, dx, dy, settled }) {
      const path = connected.includes("path") ? start.path : practice;
      const { line, length } = path ? survey(path, null) : { line: null, length: 0 };
      if (!line || !length || start.progress === null || !dx && !dy) return {};
      const { scale } = view({ ...sheet, square });
      const at = settled(pull(line as Rail, start.progress, config.progress, [dx, dy], scale), 1 / (length * scale), 1);
      return { progress: at < 0 || at > 1 ? neat(at - floor(at)) : at };
    },
  },
  display(context) {
    const { config, ports, outputs, allOutputs } = context, path = ports.path.connected ? ports.path.value : practice, at = instruments.sample(context, "progress");
    const size = { ...sheet, ...fitted(config, path && boxOf(path), sheet) }, to = view(size), wired = ports.progress.connected;
    const found = path && instruments.attempt(() => survey(path, at)), fault = found && "fault" in found ? found.fault : undefined, { line, place, length } = found && "line" in found ? found : { line: null, place: null, length: 0 };
    const spot = line && place && length > 0 && at !== null && stand(line as Rail, at, 0, to), shown = spot && inside(spot.place, sheet) ? spot : null;

    const face = board({ ...size, note: !path && "—", fault }, p => {
      outline(p, path, to, sheet, accent, { trace: true });
      if (place && line) outline(p, line.slice(0, place.distance), to, sheet, accent);
      const others = allOutputs.transform.filter((_, i) => i !== context.item).filter(transform => transform !== null);
      if (others.length) crowd(p, others, to);
      if (path === practice) p.veil({ ground: instruments.paper });
      if (!shown) return;
      const { place: at, along } = shown, ink = carriage(p, at, along, wired);
      cross(p, at, along, 36);
      p.draw.circle(...at, 3.4, { fill: "#0f1416" });
      p.draw.circle(...at, 2.2, { fill: ink });
    }, shown ? [instruments.grip(shown.place, !wired && "ride", { square: size.square }, 26).id("carriage")] : []);


    return [
      ui.ports(face, { input: "path" }),
      ui.number("progress", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      register(outputs),
    ];
  },
});
