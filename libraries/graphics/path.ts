import { all, dense, gp, type Numbers, type Pull, type Handler, type Vector2, type Vector4, type View, type Step, type Range } from "@gemma/core";
import { choice, loose, plugged } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, row } from "@gemma/ui";
import { apart, clip, fitBoard, handle, kept, limits, outline, pitch, plot, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { through } from "./outlines.ts";
import { nearest, pointAt, segments, split, still, straight, tangentAt, type Contour, type Knot, type Path as PathValue } from "./knots.ts";

const { hypot, max } = Math;
const paper = { width: 308, height: 198 }, accent = "#b18cff";
const shapes = ["Sharp", "Auto", "Smooth", "Free"] as const;
const maxPins = 60;
type Bend = typeof shapes[number];
interface Curve { readonly ends: "Open" | "Closed"; readonly bends: readonly Bend[]; readonly handles: readonly (Vector4 | null)[] }
interface Written extends Omit<Curve, "bends"> { readonly bend: Bend; readonly bends: readonly (Bend | null)[] }

function level([ix, iy, ox, oy]: Vector4): Vector4 {
  const a = hypot(ix, iy), b = hypot(ox, oy);
  if (!a || !b) return [ix, iy, ox, oy];
  let x = ox / b - ix / a, y = oy / b - iy / a, length = hypot(x, y);
  if (!length) [x, y, length] = [ox, oy, b];
  return [-x / length * a, -y / length * a, x / length * b, y / length * b];
}

const manual = ({ bends, handles }: Pick<Curve, "bends" | "handles">, i: number) => (bends[i] === "Smooth" || bends[i] === "Free") && handles[i];

function curve(config: Curve, points: readonly Vector2[]) {
  const [contour] = through(points, config.ends === "Closed", points.map((_, i): [Vector2, Vector2] | null => {
    if (config.bends[i] === "Sharp") return [[0, 0], [0, 0]];
    const own = manual(config, i);
    if (!own) return null;
    const [ix, iy, ox, oy] = config.bends[i] === "Smooth" ? level(own) : own;
    return [[ix, iy], [ox, oy]];
  })).contours;
  const knots = contour.knots.map((knot, i): Knot => {
    if (!["Smooth", "Free"].includes(config.bends[i]) || manual(config, i)) return knot;
    const [x, y, ...hands] = knot;
    for (const { side, next } of arms(contour, i)) {
      const k = 2 * side, [a, b] = contour.knots[next];
      if (!hands[k] && !hands[k + 1]) hands[k] = (a - x) / 3, hands[k + 1] = (b - y) / 3;
    }
    return [x, y, ...hands];
  });
  return { contours: [{ closed: contour.closed, knots }] };
}

const draw = (config: Curve, points: readonly Vector2[]) => points.length ? curve(config, points) : { contours: [] };

function present(list: readonly (Vector2 | null)[], { ends, bend, bends, handles }: Written) {
  const order = list.flatMap((point, i) => point ? [i] : []);
  return { order, points: list.filter(point => point !== null), own: { ends, bends: order.map(i => bends[i] ?? bend), handles: order.map(i => handles[i]) } };
}

function arms({ closed, knots }: Contour, i: number) {
  const n = knots.length;
  if (!knots[i] || n < 2) return [];
  return [{ side: 0, next: i - 1 }, { side: 1, next: i + 1 }]
    .filter(({ next }) => closed || knots[next]).map(({ side, next }) => ({ side, next: (next + n) % n }));
}
const tip = (knot: Knot, side: number): Vector2 => [knot[0] + knot[2 + 2 * side], knot[1] + knot[3 + 2 * side]];

function grab({ bends, selected }: { readonly bends: readonly Bend[]; readonly selected: number }, contour: Contour, place: Vector2, { at, from, scale }: View) {
  let held: { readonly index?: number; readonly side?: number; readonly on?: NonNullable<ReturnType<typeof nearest>> } = {}, near = 11;
  const consider = ([left, up]: Numbers, found: typeof held) => {
    const [x, y] = at([left, up]), distance = hypot(x - place[0], y - place[1]);
    if (distance < near) near = distance, held = found;
  };
  contour.knots.forEach((knot, index) => consider(knot, { index }));
  if (bends[selected] !== "Sharp")
    for (const { side } of arms(contour, selected)) consider(tip(contour.knots[selected], side), { side });
  if (near < 11) return held;
  const on = nearest(contour, from(place));
  return on && on.distance * scale < 7 ? { on } : {};
}

const filled = <T>(list: readonly T[], length: number, empty: T) => Array.from({ length }, (_, i) => list[i] ?? empty);
const replaced = <T>(list: readonly T[], i: number, value: T, empty: T) => filled(list, max(list.length, i + 1), empty).with(i, value);

function pulling(config: Written, known: ReturnType<typeof present>, selected: number, contour: Contour, at: View, square: number, wired: boolean) {
  const { points, order, own } = known, n = points.length, start = { ...own, selected };
  const unit = square / pitch, most = limits(paper, square);
  return ({ from, dx, dy }: Pull) => {
    const place: Vector2 = [from.x, from.y], held = grab(start, contour, place, at);
    const along = (n: number, way: number, i: 0 | 1, from: number) => moved(n, way, unit, kept(n, most[i], from));
    const travel = ([x, y]: Vector2, [left, up]: Numbers = [0, 0]): Vector2 => [along(x, dx, 0, left), along(y, -dy, 1, up)];

    if (held.side !== undefined) {
      if (!dx && !dy) return { bends: config.bends, handles: config.handles };
      const i = start.selected, [, , ...set] = contour.knots[i], k = 2 * held.side, other = 2 - k;
      const bend = start.bends[i] === "Free" ? "Free" : "Smooth", length = hypot(set[other], set[other + 1]);
      [set[k], set[k + 1]] = travel([set[k], set[k + 1]], contour.knots[i]);
      const pull = hypot(set[k], set[k + 1]);
      if (bend === "Smooth" && pull) {
        const share = arms(contour, i).length < 2 ? 1 : length / pull;
        set[other] = -set[k] * share, set[other + 1] = -set[k + 1] * share;
      }
      return { bends: replaced(config.bends, order[i], bend, null), handles: replaced(config.handles, order[i], set, null) };
    }
    if (held.index !== undefined) {
      const i = held.index;
      return { selected: order[i], ...(!wired && { points: points.with(i, travel(points[i])) }) };
    }
    if (wired) return {};

    const lists = { bends: filled(config.bends, n, null), handles: filled(start.handles, n, null) };
    const insert = (i: number, point: Vector2, bend: Bend, set: Vector4 | null = null) => ({
      selected: i, points: points.toSpliced(i, 0, point),
      bends: lists.bends.toSpliced(i, 0, bend === config.bend ? null : bend), handles: lists.handles.toSpliced(i, 0, set),
    });
    const [across, up] = at.from([from.x + dx, from.y + dy]), rested = (value: number, i: 0 | 1) => moved(0, value / unit, unit, { min: -most[i], max: most[i] });
    const free: Vector2 = [rested(across, 0), rested(up, 1)];
    const on = held.on ?? (contour.closed && n > 1 ? nearest(contour, at.from(place)) : null);
    if (!on) {
      const first = start.selected === 0 && n > 1, end = first ? 0 : max(0, n - 1);
      return insert(first ? 0 : n, free, (start.bends[end] ?? config.bend) === "Sharp" ? "Sharp" : "Auto");
    }
    const a = on.side, b = (a + 1) % n, side = segments(contour)[a], [left, right] = split(side, on.t);
    const fixed = (i: number) => start.bends[i] === "Sharp" || manual(start, i);
    if (manual(start, a)) lists.handles[a] = [contour.knots[a][2], contour.knots[a][3], left[2] - left[0], left[3] - left[1]];
    if (manual(start, b)) lists.handles[b] = [right[4] - right[6], right[5] - right[7], contour.knots[b][4], contour.knots[b][5]];
    const point = held.on ? travel([left[6], left[7]]) : free;
    if (!fixed(a) || !fixed(b)) return insert(a + 1, point, "Auto");
    if (straight(side)) return insert(a + 1, point, "Sharp");
    return insert(a + 1, point, "Smooth", [left[4] - left[6], left[5] - left[7], right[2] - right[0], right[3] - right[1]]);
  };
}

function without(config: Written, points: readonly Vector2[], i: number) {
  const n = points.length;
  if (i < 0) return { selected: null, points: [], bends: [], handles: [] };
  return {
    selected: n > 1 ? max(0, i - 1) : null, points: points.toSpliced(i, 1),
    bends: filled(config.bends, n, null).toSpliced(i, 1), handles: filled(config.handles, n, null).toSpliced(i, 1),
  };
}

type Row = {
  /** The points the curve runs through. */
  points: readonly (readonly [Step<10>, Step<10>] | null)[] | null;
};

type Result = {
  /** The curve. */
  path: PathValue | null;
};

export default class Path {
  static meta = {
    name: "Path",
    description: "A curve through points that you draw",
    tags: ["draw", "bezier", "curve", "pen", "spline", "line", "points", "vector", "handles", "polyline", "line chart", "line graph", "plot", "connect the dots"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
      <path d="M3 14C3 5 15 13 15 4" stroke="#b18cff"/>
      <circle cx="3" cy="14" r="1.6" fill="#ffd27a"/><circle cx="15" cy="4" r="1.6" fill="#ffd27a"/>
    </svg>`,
  };
  points: readonly (readonly [Step<10>, Step<10>])[] = [[-300, -100], [-100, 100], [100, -100], [300, 100]];
  bend: Bend = "Auto";
  bends: Written["bends"] = [];
  handles: Written["handles"] = [];
  selected: number | null = null;
  ends: "Open" | "Closed" = "Open";
  square: Range<0.000001> | null = null;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ points }) => {
      if (!points) return { path: null };
      const { points: known, own } = present(points, this);
      return { path: draw(own, known) };
    });
  }

  display({ points: list }: Row) {
    const { bend: mode, bends, handles, ends } = this, config = { bend: mode, bends, handles, ends };
    const { outputs, index } = all<Path>(), result = outputs[index];
    const wired = plugged("points"), known = present(list ?? [], config), { order, points, own } = known;
    const selected = order.indexOf(this.selected ?? -1), together = selected < 0, path = dense(result?.path ?? null) ?? draw(own, points), contour = path.contours[0];
    const sheet = fitBoard(paper, boxOf(path), this.square), at = view(sheet);
    const inside = ([x, y]: Vector2) => x > -8 && x < paper.width + 8 && y > -8 && y < paper.height + 8;
    const hands = contour && own.bends[selected] !== "Sharp"
      ? arms(contour, selected).map(({ side }) => at.at(tip(contour.knots[selected], side))) : [];
    const near = points.map((point, i): [Vector2, number] => [at.at(point), i]).filter(([place]) => inside(place)), gap = apart(near.map(([place]) => place));
    const roomy = near.length <= maxPins && gap >= 12, pins = near.filter(([, i]) => roomy || i === selected);
    const pull = pulling(config, known, selected, contour ?? { closed: false, knots: [] }, at, sheet.square, wired);
    const edit = ({ selected, ...values }: { selected?: number | null } & Record<string, unknown>) => {
      if (selected !== undefined) this.selected = selected;
      return values;
    };
    const onDrag: Handler = event => edit(pull(event));
    const remove = (i: number) => () => edit(without(config, points, i));
    const face = plot({ ...sheet, zoomTo: value => { this.square = value; }, lines: p => outline(p, path, at, paper, accent) }, p => {
      if (!points.length) {
        if (wired) p.show(null, 0, 0, paper.width, paper.height);
        else p.path("M144 99h20M154 89v20", { stroke: "quiet", width: 2 });
      }
      if (!roomy && gap >= 5 && near.length < 1000) p.path(near.map(([place]) => gp.oval(place, 2.2)).join(""), { fill: "#584787" });
      const side = contour && segments(contour)[0];
      if (side) {
        const [x, y] = at.at(pointAt(side, 0.5)), [tx, ty] = tangentAt(side, 0.5);
        const arm = (along: number, across: number): Vector2 => [x + tx * along - ty * across, y - ty * along - tx * across];
        if (inside([x, y]) && !still(side)) p.path([arm(-4, 5), arm(3, 0), arm(-4, -5)], { stroke: "#584787", width: 2.2 });
      }
      if (!together) for (const hand of hands) for (const line of clip([at.at(points[selected]), hand], paper))
        p.path(line, { stroke: "brass", width: 2.6 });
      if (!wired || points.length) p.rect(0, 0, paper.width, paper.height, { onDrag, cursor: wired ? "pointer" : "crosshair" });
      for (const [place, i] of pins.toSorted(([, a], [, b]) => Number(a === selected) - Number(b === selected))) {
        const held = together || i === selected;
        if (held) p.circle(...place, 9.4, { fill: "brass", lift: 1, opacity: loose("points") });
        handle(p, place, { port: "points", r: held ? 6.2 : 5.5, onDrag, onRightPress: !wired && remove(i), cursor: wired ? "pointer" : "grab" });
      }
      for (const hand of hands) if (inside(hand)) {
        handle(p, hand, { r: 5, hitRadius: 10, dot: "#00000000", onDrag });
      }
    });
    const bend = own.bends[max(0, selected)] ?? config.bend, mixed = together && own.bends.some(other => other !== bend);
    const onPress: Handler = ({ value }) => together ? { bend: value, bends: [], handles: [] }
      : { bends: replaced(config.bends, order[selected], value, null) };
    const point = together ? canvas(175, 32, p => p.show(null, 0, 0, 175, 32, { color: "quiet" }))
      : field(`points.${order[selected]}`, { label: "" }).width(175);
    return plate(
      face.ports({ input: "points", output: "path" }),
      canvas(paper.width, 34, p => p.show(mixed ? null : bend, 0, 0, paper.width, 34, { type: choice(...shapes), onPress })),
      row(point, canvas(126, 32, p => {
        p.show("All", 0, 0, 42, 32, { fill: together ? "down" : "key", onPress: !!points.length && (() => { this.selected = null; }) });
        p.show("Remove", 46, 0, 80, 32, { fill: "key", onPress: !wired && !!points.length && remove(selected) });
      })),
      field("ends", { label: "" }),
    );
  }
}
