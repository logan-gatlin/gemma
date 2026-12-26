import { array, choice, clamp, gp, input, instruments, literal, node, number, output, ui, union, vector, type Numbers, type Vector2, type Vector4, type View } from "@gemma/core";
import { apart, board, clip, fitted, kept, limits, outline, pin, pitch, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { through } from "./outlines.ts";
import { nearest, path, pointAt, segments, split, still, straight, tangentAt, type Contour, type Knot } from "./knots.ts";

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

export default node({
  name: "Path",
  description: "A curve through points that you draw",
  tags: ["draw", "bezier", "curve", "pen", "spline", "line", "points", "vector", "handles", "polyline", "line chart", "line graph", "plot", "connect the dots"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
    <path d="M3 14C3 5 15 13 15 4" stroke="#b18cff"/>
    <circle cx="3" cy="14" r="1.6" fill="#ffd27a"/><circle cx="15" cy="4" r="1.6" fill="#ffd27a"/>
  </svg>`,
  inputs: { points: input(array(union(vector(2), literal(null))), [[-300, -100], [-100, 100], [100, -100], [300, 100]], "The points the curve runs through.") },
  outputs: { path: output(path(), "The curve.") },
  types: {} as { data: { draw: { readonly square: number }; bend: Bend } },
  config: { bend: "Auto", bends: [], handles: [], selected: null as number | null, ends: "Open", square: null as number | null },
  view: ["selected", "square"],
  validate: {
    bend: choice(...shapes), bends: array(union(choice(...shapes), literal(null))), handles: array(union(vector(4), literal(null))),
    selected: union(number(), literal(null)), ends: choice("Open", "Closed"), square: squareRule,
  },
  execute({ inputs: { points }, config }) {
    if (!points) return null;
    const { points: known, own } = present(points, config);
    return { path: draw(own, known) };
  },
  actions: {
    draw(event) {
      const { from, dx, dy, moved, settled, data: { square } } = event, wired = event.connected.includes("points");
      const { order, points, own } = present(event.start.points ?? [], event.start), n = points.length;
      const start = { ...event.start, ...own, selected: order.indexOf(event.start.selected ?? -1) };
      const [contour] = curve(start, points).contours, at = view({ ...paper, square }), unit = square / pitch, most = limits(paper, square);
      const place: Vector2 = [from.x, from.y], still = !dx && !dy, held = grab(start, contour, place, at);
      const along = (n: number, way: number, i: 0 | 1, from: number) => moved(n, way, unit, kept(n, most[i], from));
      const travel = ([x, y]: Vector2, [left, up]: Numbers = [0, 0]): Vector2 => [along(x, dx, 0, left), along(y, -dy, 1, up)];

      if (held.side !== undefined) {
        if (still) return {};
        const i = start.selected, [, , ...set] = contour.knots[i], k = 2 * held.side, other = 2 - k;
        const bend = start.bends[i] === "Free" ? "Free" : "Smooth", length = hypot(set[other], set[other + 1]);
        [set[k], set[k + 1]] = travel([set[k], set[k + 1]], contour.knots[i]);
        const pull = hypot(set[k], set[k + 1]);
        if (bend === "Smooth" && pull) {
          const share = arms(contour, i).length < 2 ? 1 : length / pull;
          set[other] = -set[k] * share, set[other + 1] = -set[k + 1] * share;
        }
        return { bends: replaced(event.start.bends, order[i], bend, null), handles: replaced(event.start.handles, order[i], set, null) };
      }
      if (held.index !== undefined) {
        const i = held.index;
        return { selected: order[i], ...(!wired && { points: points.with(i, travel(points[i])) }) };
      }
      if (wired) return {};

      const lists = { bends: filled(event.start.bends, n, null), handles: filled(start.handles, n, null) };
      const insert = (i: number, point: Vector2, bend: Bend, set: Vector4 | null = null) => ({
        selected: i, points: points.toSpliced(i, 0, point),
        bends: lists.bends.toSpliced(i, 0, bend === event.start.bend ? null : bend), handles: lists.handles.toSpliced(i, 0, set),
      });
      const [across, up] = at.from([from.x + dx, from.y + dy]), rested = (value: number, i: 0 | 1) => clamp(settled(value, unit), -most[i], most[i]);
      const free: Vector2 = [rested(across, 0), rested(up, 1)];
      const on = held.on ?? (contour.closed && n > 1 ? nearest(contour, at.from(place)) : null);
      if (!on) {
        const first = start.selected === 0 && n > 1, end = first ? 0 : max(0, n - 1);
        return insert(first ? 0 : n, free, start.bends[end] === "Sharp" ? "Sharp" : "Auto");
      }
      const a = on.side, b = (a + 1) % n, side = segments(contour)[a], [left, right] = split(side, on.t);
      const fixed = (i: number) => start.bends[i] === "Sharp" || manual(start, i);
      if (manual(start, a)) lists.handles[a] = [contour.knots[a][2], contour.knots[a][3], left[2] - left[0], left[3] - left[1]];
      if (manual(start, b)) lists.handles[b] = [right[4] - right[6], right[5] - right[7], contour.knots[b][4], contour.knots[b][5]];
      const point = held.on ? travel([settled(left[6], unit / 100), settled(left[7], unit / 100)]) : free;
      if (!fixed(a) || !fixed(b)) return insert(a + 1, point, "Auto");
      if (straight(side)) return insert(a + 1, point, "Sharp");
      return insert(a + 1, point, "Smooth", [left[4] - left[6], left[5] - left[7], right[2] - right[0], right[3] - right[1]]);
    },
    bend: ({ start: { points }, config: { bends, selected }, data }) => selected !== null && points?.[selected]
      ? { bends: replaced(bends, selected, data, null) } : { bend: data, bends: [], handles: [] },
    all: () => ({ selected: null }),
    remove({ config, connected }) {
      const { points, bends, handles, selected } = config, n = points.length;
      if (connected.includes("points") || !n) return {};
      if (selected === null || !points[selected]) return { selected: null, points: [], bends: [], handles: [] };
      return {
        selected: n > 1 ? max(0, selected - 1) : null, points: points.toSpliced(selected, 1),
        bends: filled(bends, n, null).toSpliced(selected, 1), handles: filled(handles, n, null).toSpliced(selected, 1),
      };
    },
  },
  display(context) {
    const { config, ports } = context, wired = ports.points.connected;
    const { order, points, own } = present(instruments.sample(context, "points") ?? [], config), selected = order.indexOf(config.selected ?? -1), all = selected < 0;
    const path = context.outputs.path ?? draw(own, points), contour = path.contours[0];
    const sheet = { ...paper, ...fitted(context, boxOf(path), paper) }, at = view(sheet);
    const inside = ([x, y]: Vector2) => x > -8 && x < paper.width + 8 && y > -8 && y < paper.height + 8;
    const hands = contour && own.bends[selected] !== "Sharp"
      ? arms(contour, selected).map(({ side }) => at.at(tip(contour.knots[selected], side))) : [];
    const near = points.map((point, i): [Vector2, number] => [at.at(point), i]).filter(([place]) => inside(place)), gap = apart(near.map(([place]) => place));
    const roomy = near.length <= maxPins && gap >= 12, pins = near.filter(([, i]) => roomy || i === selected);

    const note = !points.length && (wired ? "—" : "Click to add a point");
    const face = board({ ...sheet, note }, p => {
      if (contour) outline(p, path, at, paper, accent);
      if (!roomy && gap >= 5 && near.length < 1000) p.draw.path(near.map(([place]) => gp.oval(place, 2.2)).join(""), { fill: instruments.tint(accent, -0.5) });
      const side = contour && segments(contour)[0];
      if (side) {
        const [x, y] = at.at(pointAt(side, 0.5)), [tx, ty] = tangentAt(side, 0.5);
        const arm = (along: number, across: number) => `${x + tx * along - ty * across} ${y - ty * along - tx * across}`;
        if (inside([x, y]) && !still(side))
          p.path(`M${arm(-4, 5)}L${arm(3, 0)}L${arm(-4, -5)}`, instruments.tint(accent, -0.5), 2.2);
      }
      const middle = all ? null : at.at(points[selected]);
      if (middle) for (const hand of hands) for (const [[x1, y1], [x2, y2]] of clip([middle, hand], paper)) p.rod(x1, y1, x2, y2, 2.6, "brass");
      for (const [place, i] of pins.toSorted(([, a], [, b]) => Number(a === selected) - Number(b === selected))) {
        const held = all || i === selected;
        if (held) p.draw.circle(...place, 9.4, { fill: "#5d3a0c", shadow: p.cast(1) });
        if (held) p.draw.circle(...place, 8.7, { fill: gp.linear("#ffd9a3", "#f09a35") });
        pin(p, place, { r: held ? 6.2 : 5.5, locked: wired });
      }
      for (const hand of hands) if (inside(hand)) pin(p, hand, { r: 4.6, dot: "#00000000" });
    }, [
      gp.div().absolute().left(0).top(0).size(paper.width, paper.height).overflowHidden()
        .cursor(wired ? "OperationNotAllowed" : "crosshair").onDrag((!wired || points.length > 0) && ui.action("draw", { square: sheet.square }), { follows: true })
        .children([...pins.map(([place]) => place), ...hands.filter(inside)]
          .map((at, i) => instruments.grip(at, undefined, undefined, 18).cursor(i < pins.length && wired ? "pointer" : "grab"))),
    ]);

    const place = ["X", "Y"].map((label, axis) => ui.number("points", { path: [config.selected ?? order.length, axis], label, step: 10, unused: all }));
    const bend = own.bends[max(0, selected)] ?? config.bend;
    return [
      ui.ports(ui.ports(face, { input: "points" }), { output: "path" }),
      ui.select("bend", { options: shapes, from: all && own.bends.some(other => other !== bend) ? null : bend, action: "bend" }),
      ui.row([...place, instruments.springKeys([["all", "All", !points.length, { down: all }], ["remove", "Remove", wired || !points.length]], { width: 126 })]),
      ui.select("ends", { options: ["Open", "Closed"] }),
    ];
  },
});
