import { array, choice, gp, input, instruments, integer, literal, ui, union, vector } from "@gemma/core";
import { board, clip, outline, pin, rescale, settle, slats, squareRule, view } from "./board.js";
import { through } from "./outlines.js";
import { nearest, path, pointAt, segments, split, still, straight, tangentAt } from "./knots.js";

const { hypot, max } = Math;
const paper = { width: 308, height: 198 }, accent = "#b18cff";
const bends = { sharp: "Sharp", auto: "Auto", smooth: "Smooth", free: "Free" };
const maxPins = 60;

function level([ix, iy, ox, oy]) {
  const a = hypot(ix, iy), b = hypot(ox, oy);
  if (!a || !b) return [ix, iy, ox, oy];
  let x = ox / b - ix / a, y = oy / b - iy / a, length = hypot(x, y);
  if (!length) [x, y, length] = [ox, oy, b];
  return [-x / length * a, -y / length * a, x / length * b, y / length * b];
}

const manual = ({ bends, handles }, i) => (bends[i] === "smooth" || bends[i] === "free") && handles[i];

function curve(config, points) {
  const contour = through(points, config.ends === "closed", points.map((_, i) => {
    if (config.bends[i] === "sharp") return [[0, 0], [0, 0]];
    const own = manual(config, i);
    if (!own) return null;
    const [ix, iy, ox, oy] = config.bends[i] === "smooth" ? level(own) : own;
    return [[ix, iy], [ox, oy]];
  }));
  contour.knots.forEach((knot, i) => {
    if (!["smooth", "free"].includes(config.bends[i]) || manual(config, i)) return;
    for (const { side, next } of arms(contour, i)) {
      if (knot[2 + 2 * side] || knot[3 + 2 * side]) continue;
      for (const axis of [0, 1]) knot[2 + 2 * side + axis] = (contour.knots[next][axis] - knot[axis]) / 3;
    }
  });
  return contour;
}

const draw = (config, points) => ({ contours: points.length ? [curve(config, points)] : [] });

function arms({ closed, knots }, i) {
  const n = knots.length;
  if (!knots[i] || n < 2) return [];
  return [{ side: 0, next: i - 1 }, { side: 1, next: i + 1 }]
    .filter(({ next }) => closed || knots[next]).map(({ side, next }) => ({ side, next: (next + n) % n }));
}
const tip = (knot, side) => [knot[0] + knot[2 + 2 * side], knot[1] + knot[3 + 2 * side]];

function grab({ bends, selected }, contour, place, { at, from, scale }) {
  let held = {}, near = 11;
  const consider = (point, found) => {
    const [x, y] = at(point), distance = hypot(x - place[0], y - place[1]);
    if (distance < near) near = distance, held = found;
  };
  contour.knots.forEach((knot, index) => consider(knot, { index }));
  if (bends[selected] !== "sharp")
    for (const { side } of arms(contour, selected)) consider(tip(contour.knots[selected], side), { side });
  if (near < 11) return held;
  const on = nearest(contour, from(place));
  return on && on.distance * scale < 7 ? { on } : {};
}

const filled = (list, length, empty) => Array.from({ length }, (_, i) => list[i] ?? empty);
const replaced = (list, i, value, empty) => filled(list, max(list.length, i + 1), empty).with(i, value);

export default {
  name: "Path",
  description: "A curve through points that you draw",
  tags: ["bezier", "curve", "pen", "spline", "line", "points", "vector", "handles"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
    <path d="M3 14C3 5 15 13 15 4" stroke="#b18cff"/>
    <circle cx="3" cy="14" r="1.6" fill="#ffd27a"/><circle cx="15" cy="4" r="1.6" fill="#ffd27a"/>
  </svg>`,
  inputs: { points: input(array(vector(2)), [[-300, -100], [-100, 100], [100, -100], [300, 100]]) },
  outputs: { path: path() },
  config: { bends: [], handles: [], selected: 3, ends: "open", square: 100 },
  validate: {
    bends: array(choice(...Object.keys(bends))), handles: array(union(vector(4), literal(null))),
    selected: integer({ min: 0 }), ends: choice("open", "closed"), square: squareRule,
  },
  pixels: false,
  execute({ inputs: { points }, config }) {
    return points && { path: draw(config, points) };
  },
  actions: {
    rescale,
    draw(event) {
      const { start, inputs, from, dx, dy, shift } = event, wired = event.connected.includes("points");
      const points = wired ? inputs.points ?? [] : start.points, n = points.length;
      const contour = curve(start, points), at = view({ ...paper, square: start.square });
      const place = [from.x * paper.width, from.y * paper.height];
      const moved = dx || dy, reach = (shift ? 0.1 : 1) / at.scale;
      const travel = ([x, y]) => [x + dx * paper.width * reach, y - dy * paper.height * reach]
        .map(value => settle(value, start.square, shift));
      const held = grab(start, contour, place, at);

      if (held.side !== undefined) {
        if (!moved) return {};
        const i = start.selected, set = contour.knots[i].slice(2), k = 2 * held.side, other = 2 - k;
        const bend = start.bends[i] === "free" ? "free" : "smooth", length = hypot(set[other], set[other + 1]);
        [set[k], set[k + 1]] = travel([set[k], set[k + 1]]);
        const pull = hypot(set[k], set[k + 1]);
        if (bend === "smooth" && pull) {
          const share = arms(contour, i).length < 2 ? 1 : length / pull;
          set[other] = -set[k] * share, set[other + 1] = -set[k + 1] * share;
        }
        return { bends: replaced(start.bends, i, bend, "auto"), handles: replaced(start.handles, i, set, null) };
      }
      if (held.index !== undefined) {
        const i = held.index;
        return { selected: i, ...(moved && { points: points.with(i, travel(points[i])) }) };
      }
      if (wired) return {};

      const lists = { bends: filled(start.bends, n, "auto"), handles: filled(start.handles, n, null) };
      const insert = (i, point, bend, set = null) => ({
        selected: i, points: points.toSpliced(i, 0, point),
        bends: lists.bends.toSpliced(i, 0, bend), handles: lists.handles.toSpliced(i, 0, set),
      });
      const on = held.on ?? (contour.closed && n > 1 ? nearest(contour, at.from(place)) : null);
      if (!on) {
        const first = start.selected === 0 && n > 1, end = first ? 0 : max(0, n - 1);
        return insert(first ? 0 : n, travel(at.from(place)), start.bends[end] === "sharp" ? "sharp" : "auto");
      }
      const a = on.side, b = (a + 1) % n, side = segments(contour)[a], [left, right] = split(side, on.t);
      const fixed = i => lists.bends[i] === "sharp" || manual(start, i);
      if (manual(start, a)) lists.handles[a] = [...contour.knots[a].slice(2, 4), left[2] - left[0], left[3] - left[1]];
      if (manual(start, b)) lists.handles[b] = [right[4] - right[6], right[5] - right[7], ...contour.knots[b].slice(4)];
      const near = held.on ? left.slice(6).map(value => settle(value, start.square / 100)) : at.from(place);
      const point = moved || !held.on ? travel(near) : near;
      if (!fixed(a) || !fixed(b)) return insert(a + 1, point, "auto");
      if (straight(side)) return insert(a + 1, point, "sharp");
      return insert(a + 1, point, "smooth", [left[4] - left[6], left[5] - left[7], right[2] - right[0], right[3] - right[1]]);
    },
    remove({ config, connected }) {
      const { points, bends, handles, selected } = config, n = points.length;
      if (connected.includes("points") || !points[selected]) return {};
      return {
        selected: max(0, selected - 1), points: points.toSpliced(selected, 1),
        bends: filled(bends, n, "auto").toSpliced(selected, 1), handles: filled(handles, n, null).toSpliced(selected, 1),
      };
    },
  },
  display(context) {
    const { config, ports } = context, wired = ports.points.connected, { selected } = config;
    const points = instruments.sample(context, "points") ?? [];
    const path = context.output("path") ?? draw(config, points), contour = path.contours[0];
    const at = view({ ...paper, square: config.square }), chosen = points[selected] !== undefined;
    const inside = ([x, y]) => x > -8 && x < paper.width + 8 && y > -8 && y < paper.height + 8;
    const hands = contour && config.bends[selected] !== "sharp"
      ? arms(contour, selected).map(({ side }) => at.at(tip(contour.knots[selected], side))) : [];
    const pins = points.map((point, i) => [at.at(point), i])
      .filter(([place, i]) => inside(place) && (points.length <= maxPins || i === selected));

    const face = board({ ...paper, square: config.square, keys: "rescale" }, p => {
      if (!points.length) {
        if (!wired) p.text(paper.width / 2, paper.height / 2 - 6, "Click to add a point", "#6d7b80", 14, "middle", undefined, false);
        return;
      }
      if (contour) outline(p, path, at, paper, accent);
      const side = contour && segments(contour)[0];
      if (side) {
        const [x, y] = at.at(pointAt(side, 0.5)), [tx, ty] = tangentAt(side, 0.5);
        const arm = (along, across) => `${x + tx * along - ty * across} ${y - ty * along - tx * across}`;
        if (inside([x, y]) && !still(side))
          p.path(`M${arm(-4, 5)}L${arm(3, 0)}L${arm(-4, -5)}`, instruments.tint(accent, -0.5), 2.2);
      }
      const middle = chosen && at.at(points[selected]);
      for (const hand of hands) for (const [[x1, y1], [x2, y2]] of clip([middle, hand], paper)) p.rod(x1, y1, x2, y2, 2.6, "brass");
      for (const [place, i] of pins) if (i !== selected) pin(p, place, { r: 5.5, locked: wired });
      if (middle && inside(middle)) {
        p.draw.circle(...middle, 9.4, { fill: "#5d3a0c", shadow: p.cast(1) });
        p.draw.circle(...middle, 8.7, { fill: gp.linear("#ffd9a3", "#f09a35") });
        pin(p, middle, { r: 6.2, locked: wired });
      }
      for (const hand of hands) if (inside(hand)) pin(p, hand, { r: 4.6, dot: "#00000000" });
    }, [
      gp.div().absolute().left(0).top(0).size(paper.width, paper.height).overflowHidden()
        .cursor(wired ? "Arrow" : "crosshair").onDrag(ui.action("draw"))
        .children([...pins.map(([place]) => place), ...hands.filter(inside)].map(([x, y], i) => gp.div().absolute()
          .left(x - 9).top(y - 9).size(18).cursor(i < pins.length && wired ? "pointer" : "grab"))),
    ]);

    const coordinate = (label, axis) => [ui.legend(label),
      chosen ? ui.item("points", { index: [selected, axis], label: "", compact: true }) : ui.fill({ width: 80, height: 28 }, slats())];
    const locked = wired || !chosen;
    const remove = gp.row().sizeFull().padding(2).rounded(6).bg("#202628").child(
      gp.row().sizeFull().relative().justifyCenter().rounded(4)
        .child(instruments.keycap(false, locked ? "#b9c0c2" : instruments.ivory))
        .child(gp.text("Remove").fontSize(13).weight(600).color(locked ? "#7d888c" : instruments.ink)));
    if (!locked) remove.cursor("pointer").onPress(ui.action("remove"));
    return [
      ui.ports(ui.ports(face, { input: "points" }), { output: "path" }),
      ui.select("bends", {
        options: Object.keys(bends), labels: Object.values(bends), color: instruments.amber, wrap: false, index: selected, missing: "auto",
      }),
      ui.row([...coordinate("X", 0), ...coordinate("Y", 1), ui.fixed(82, 34, remove)]),
      instruments.bank("ends", ["open", "closed"], { labels: ["Open", "Closed"] }),
    ];
  },
};
