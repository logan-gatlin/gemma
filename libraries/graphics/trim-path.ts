import { choice, clamp, filled, input, instruments, node, number, output, ui, type Vector2 } from "@gemma/core";
import { board, fitted, outline, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { path, type Path } from "./knots.ts";
import { measure, trim } from "./measure.ts";
import { bracket, carriage, chevron, inside, neat, practice, pull, stand, type Rail } from "./rail.ts";

const { abs, max, min } = Math;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", keys = ["start", "end", "offset"] as const;
type Key = typeof keys[number];
type Shares = Readonly<Record<Key, number>>;
const orders = ["In turn", "Together"] as const;
const cut = (path: Path, { start, end, offset }: Shares, contours: string) => trim(path, { start, end, offset, together: contours === "Together" });

function railOf(path: Path, contours: string) {
  const line = contours === "Together" && path.contours.length > 1
    ? path.contours.map(contour => measure({ contours: [contour] })).reduce((a, b) => b.length > a.length ? b : a) : measure(path);
  return line.length > 0 && Number.isFinite(line.length) ? line as Rail : null;
}

function standing({ ring }: Rail, { start, end, offset }: Shares) {
  const held = (n: number) => ring ? n : clamp(n);
  return { start: held(start + offset), end: held(end + offset), offset: held((start + end) / 2 + offset) };
}

export default node({
  name: "Trim Path",
  description: "Keep the part of a path between two places",
  tags: ["draw", "trim", "write", "cut", "reveal", "line", "start", "end", "offset", "section", "arc", "dash", "animate", "stroke", "draw on", "write on"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
    <path d="M1.2 11.5L3.4 10.4M14.6 7.6L16.8 6.5" stroke="#b18cff" stroke-opacity=".5"/>
    <path d="M6 9C7 6.6 8.2 7 9 9S11 11.4 12 9" stroke="#b18cff" stroke-width="2"/>
    <path d="M5.8 3.6H3.6v10.8h2.2M12.2 3.6h2.2v10.8h-2.2" stroke="#ffd27a" stroke-linejoin="round"/>
  </svg>`,
  inputs: {
    path: input(path(), null, "The path to cut."),
    start: input(number(), 0, "Where the kept part begins, from 0 to 1 along the path."),
    end: input(number(), 1, "Where the kept part ends, from 0 to 1 along the path."),
    offset: input(number(), 0, "How far the kept part slides along the path, where 1 is once around."),
  },
  outputs: { path: output(path(), "The part that is kept.") },
  types: {} as { data: { pull: { readonly key: Key; readonly square: number } } },
  config: { contours: "In turn", square: null as number | null },
  view: ["square"],
  validate: { contours: choice(...orders), square: squareRule },
  execute({ inputs, config }) {
    if (!filled(inputs)) return null;
    return { path: cut(inputs.path, inputs, config.contours) };
  },
  actions: {
    pull({ config, start: first, connected, data: { key, square }, dx, dy, settled }) {
      const path = connected.includes("path") ? first.path : practice;
      const line = path && railOf(path, first.contours);
      if (!line || !dx && !dy || !filled(first, ...keys)) return {};
      const now = { ...first, [key]: config[key] }, { scale } = view({ ...sheet, square });
      const place = pull(line, standing(line, first)[key], standing(line, now)[key], [dx, dy], scale), unit = 1 / (line.length * scale);
      if (key === "offset") return { offset: settled(place - (first.start + first.end) / 2, unit, 1) };
      const value = settled(place - first.offset, unit, 1), other = key === "start" ? "end" : "start", wall = first[other];
      if (connected.includes(other)) return { [key]: value };
      const lap = line.ring ? 1 : Infinity, below = key === "start" ? first.start <= wall : first.end < wall;
      return { [key]: below ? max(neat(wall - lap), min(wall, value)) : min(neat(wall + lap), max(wall, value)) };
    },
  },
  display(context) {
    const { config, ports, error } = context, path = ports.path.connected ? ports.path.value : practice, size = { ...sheet, ...fitted(context, path && boxOf(path), sheet) }, at = view(size);
    const values = instruments.samples(context, keys), locked = (key: Key) => ports[key].connected;
    const kept = path === practice && filled(values) ? cut(path, values, config.contours) : context.outputs.path;
    const line = path && filled(values) ? railOf(path, config.contours) : null, parts: { readonly key: Key; readonly side: number; readonly place: Vector2; readonly along: Vector2 }[] = [];
    let roomy = false;
    if (line && filled(values)) {
      const { start, end } = values, places = standing(line, values), [low, high] = start <= end ? ["start", "end"] as const : ["end", "start"] as const;
      roomy = abs(end - start) * line.length * at.scale > 44;
      if (roomy) parts.push({ key: "offset", side: 0, ...stand(line, places.offset, 0, at) });
      parts.push({ key: low, side: 1, ...stand(line, places[low], 1, at) }, { key: high, side: -1, ...stand(line, places[high], -1, at) });
    }
    const shown = parts.filter(({ place }) => inside(place, sheet));

    const face = board({ ...size, note: !path && "—", fault: error }, p => {
      outline(p, path, at, sheet, accent, { trace: true });
      outline(p, kept, at, sheet, accent);
      if (path === practice) p.veil({ ground: instruments.paper });
      for (const { key, side, place, along: [ux, uy] } of shown) {
        if (side) bracket(p, place, [side * ux, side * uy], locked(key));
        else {
          const ink = carriage(p, place, [ux, uy], locked(key));
          for (const along of [-3, 3]) chevron(p, place, [ux, uy], along, ink);
        }
      }
    }, shown.map(({ key, side, place: [x, y], along: [ux, uy] }) => {
      const out = roomy ? 0 : 9 * side;
      return instruments.grip([x - out * ux, y - out * uy], !locked(key) && "pull", { key, square: size.square }).id(key);
    }));

    const share = { format: "percentage" as const, span: [0, 1] as const, ...!line?.ring && { min: 0, max: 1 } };
    return [
      ui.ports(face, { input: "path", output: "path" }),
      ui.number("start", share),
      ui.number("end", share),
      ui.number("offset", { format: "percentage" }),
      ui.select("contours", { options: orders, label: "Contours", unused: path !== practice && path?.contours.length === 1 }),
    ];
  },
});
