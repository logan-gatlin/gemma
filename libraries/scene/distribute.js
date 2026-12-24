import { array, choice, gp, input, instruments, number, role, transforms, ui, union, vector } from "@gemma/core";
import { bounds, path } from "@gemma/graphics";
import { board, outline, pin, pitch, settle, squareRule, view } from "@gemma/graphics/board.js";
import { lengthOf, placed } from "@gemma/motion/elements.js";
import { arrange, element, isUsed, layouts, limit, originOf, planeNames, total } from "./layouts.js";
import { dots, fields, glass, letters, name, reading } from "./rows.js";

const { abs, atan2, floor, hypot, max, min, PI, round } = Math;
const paper = { width: 264, height: 242 }, accent = "#8fd0c0", ink = "#2b6a5e";
const keys = ["count", "rows", "spacing", "radius", "angle", "position"];
const axisLetters = { Wall: ["X", "Y"], Floor: ["X", "Z"] };

const flatten = { Wall: ([x, y]) => [x, y], Floor: ([x, , z]) => [x, -z] };
const spin = (degrees, v) => transforms.direction(transforms.from({ rotation: degrees }), v);

function extentOf(places) {
  const range = axis => places.reduce(([low, high], place) => [min(low, place[axis]), max(high, place[axis])], [Infinity, -Infinity]);
  return places.length ? [range(0), range(1)] : [[0, 0], [0, 0]];
}

const squares = Array.from({ length: 33 }, (_, i) => Number([1, 2, 5][i % 3] + "e" + (floor(i / 3) - 3)));
const roomFor = spare => [paper.width, paper.height].map(n => (n / 2 - 12 - spare) / pitch), least = spare => (18 + spare) / pitch;

function scalesOf(places, wired) {
  if (wired || !places.length) return squares;
  const extent = extentOf(places), room = roomFor(0), size = max(...extent.map(([low, high]) => high - low));
  const need = max(...extent.flatMap((range, axis) => range.map(n => abs(n) / room[axis])));
  const fit = squares.find(n => n >= need) ?? squares.at(-1);
  return squares.filter(n => n >= fit && (n === fit || !size || size / n >= least(0)));
}

const steps = n => max(0, floor(n) - 1) / 2;
function armOf(kind, { count, rows, spacing, radius, angle }) {
  if (kind === "Ring") return floor(count) > 0 ? spin(angle, [radius, 0]) : null;
  if (!(total(kind, { count, rows }) > 1)) return null;
  return spin(angle, [steps(count) * (spacing[0] ?? spacing), kind === "Grid" ? -steps(rows) * (spacing[1] ?? spacing) : 0]);
}
const held = (kind, connected) => (kind === "Grid" ? ["spacing"] : [kind === "Ring" ? "radius" : "spacing", "angle"])
  .every(key => connected.includes(key));

const side = 22;
function drag({ start, inputs, connected, dx, dy, shift, data: { square } }) {
  const now = { ...start, ...Object.fromEntries(keys.filter(key => connected.includes(key)).map(key => [key, inputs[key]])) };
  if (!dx && !dy || keys.some(key => isUsed(start.layout, key) && now[key] === null)) return null;
  const reach = side / pitch * square * (shift ? 0.1 : 1), at = position => flatten[start.plane](originOf(position, start.plane));
  const boxOf = settings => extentOf((arrange({ ...settings, position: [0, 0, 0] }).elements ?? []).map(({ position }) => at(position)));
  const [full, room] = [0, 1].map(spare => roomFor(spare).map(n => n * square));
  return { now, by: [dx * reach, -dy * reach], middle: at(now.position), boxOf, room, full };
}

const actions = {
  move(event) {
    const { start, shift, data: { square } } = event, dragged = drag(event);
    if (!dragged) return {};
    const { now, by, middle, boxOf, room, full } = dragged, box = boxOf(now), position = [...start.position];
    const [x, y] = middle.map((n, axis) => {
      const [low, high] = box[axis], to = n + by[axis], limited = (from, end) => settle(max(from, min(end, to)), square, shift);
      if (high - low < 2 * room[axis]) return limited(-room[axis] - low, room[axis] - high);
      return high - low > 2 * full[axis] ? limited(-room[axis], room[axis]) : n;
    });
    position[0] = x;
    position[start.plane === "Floor" ? 2 : 1] = start.plane === "Floor" ? 0 - y : y;
    return { position, square };
  },
  pull(event) {
    const { start, connected, shift, data: { square } } = event, kind = start.layout, dragged = drag(event);
    const from = dragged && armOf(kind, dragged.now);
    if (!from) return {};
    const { now, by, middle, boxOf, room } = dragged, to = from.map((n, axis) => {
      const most = room[axis] - abs(middle[axis]), next = n + by[axis];
      return most > 0 ? max(-most, min(most, next)) : next;
    });
    const [columns, rows] = [steps(now.count), steps(now.rows)], next = {};
    if (kind === "Grid") {
      const [x, y] = spin(-now.angle, to), [across, down] = start.spacing;
      next.spacing = [columns ? x / columns : across, rows ? -y / rows : down];
    } else {
      const length = kind === "Ring" ? now.radius : now.spacing[0] ?? now.spacing, sign = length < 0 ? -1 : 1;
      if (!connected.includes("angle")) {
        const degrees = atan2(sign * to[1], sign * to[0]) * 180 / PI, corner = 45 * round(degrees / 45), whole = shift ? 10 : 1;
        const near = !shift && abs(degrees - corner) < 2.5 ? corner : round(degrees * whole) / whole;
        next.angle = near + 360 * round((start.angle - near) / 360);
      }
      const [along] = spin(-(next.angle ?? now.angle), to);
      if (kind === "Ring") next.radius = along;
      else next.spacing = [along / columns, start.spacing[1]];
    }
    const box = boxOf({ ...now, ...next }), size = max(...box.map(([low, high]) => high - low));
    const most = min(...box.flatMap(([low, high], axis) => [low < 0 ? (room[axis] + middle[axis]) / -low : 1, high > 0 ? (room[axis] - middle[axis]) / high : 1]));
    const smallest = size ? least(2) * square / size : 0;
    if (most < smallest) return {};
    const fit = max(min(1, most), smallest), fine = (n, count) => settle(n * fit, square / max(1, count), shift);
    if (kind === "Ring") next.radius = fine(next.radius, 1);
    else next.spacing = [columns ? fine(next.spacing[0], columns) : next.spacing[0], kind === "Grid" && rows ? fine(next.spacing[1], rows) : next.spacing[1]];
    return { ...next, square };
  },
};

function studs({ draw, path: stroke }, places, tipOf) {
  if (!places.length) return 0;
  let near = Infinity;
  for (let i = 1; i < places.length; i++) near = min(near, hypot(places[i][0] - places[i - 1][0], places[i][1] - places[i - 1][1]) || near);
  if (places.length > 400) return dots(draw, places, near > 3 ? 2 : 1.4, ink), 1;
  const r = max(1.4, min(4.6, near * 0.21)), at = (x, y) => x.toFixed(2) + " " + y.toFixed(2);
  let bodies = "";
  places.forEach(([x, y], i) => {
    const [u, v] = tipOf(i), length = hypot(u, v), reach = r * (1 + 0.95 * length);
    if (length < 0.1) return bodies += `M${at(x - r, y)}a${r} ${r} 0 1 1 ${2 * r} 0a${r} ${r} 0 1 1 ${-2 * r} 0Z`;
    const [cos, sin] = [r / reach, Math.sqrt(1 - (r / reach) ** 2)], [a, b] = [u / length, v / length];
    const side = sign => at(x + r * (a * cos - sign * b * sin), y + r * (b * cos + sign * a * sin));
    bodies += `M${at(x + a * reach, y + b * reach)}L${side(1)}A${r} ${r} 0 1 1 ${side(-1)}Z`;
  });
  draw.path(bodies, { fill: ink });
  if (r > 3) stroke(bodies, "#ffffffb0", 0.8);
  return r;
}

function stairs(count) {
  return glass((draw, width, height) => {
    if (!count) return draw.line(width / 2 - 5, height / 2, width / 2 + 5, height / 2, { color: instruments.dim, width: 1.6, round: true });
    const [left, w, low, tall] = [22, width - 44, height - 6, height - 12], steps = min(count, 160), step = w / steps;
    let area = `M${left} ${low}`;
    for (let i = 0; i < steps; i++) area += `L${(left + i * step).toFixed(2)} ${(low - tall * i / max(1, steps - 1)).toFixed(2)}H${(left + (i + 1) * step).toFixed(2)}`;
    draw.path(area + `V${low}Z`, { fill: instruments.mint + "3c" });
    draw.path(area, { stroke: instruments.mint, strokeWidth: 1.4 });
    draw.text(12, height / 2 + 4.5, "0", { size: 12, color: instruments.low, align: "middle", bold: true });
    draw.text(width - 11, height / 2 + 4.5, count > 1 ? "1" : "", { size: 12, color: instruments.low, align: "middle", bold: true });
  });
}

export default {
  name: "Distribute",
  description: "Places for copies on a line, a ring, a grid, a path or points",
  tags: ["clone", "cloner", "copies", "array", "repeat", "layout", "line", "ring", "circle", "radial", "grid", "path", "points", "scatter",
    "position", "order", "index", "elements", "2d", "3d"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <circle cx="9" cy="9" r="6" stroke-opacity=".45"/><g fill="currentColor" stroke="none"><circle cx="15" cy="9" r="2.1"/><circle cx="9" cy="3" r="2.1"/><circle cx="3" cy="9" r="2.1"/><circle cx="9" cy="15" r="2.1"/></g>
  </svg>`,
  inputs: {
    guide: role("optional", union(path(), placed)),
    count: input(number(), 5),
    rows: input(number(), 5),
    radius: input(number(), 200),
    angle: input(number(), 0),
    spacing: input(union(number(), vector(2)), [100, 100]),
    position: input(union(vector(2), vector(3)), [0, 0, 0]),
  },
  config: { layout: "Grid", plane: "Wall", turn: "Follow", square: 100 },
  validate: {
    layout: choice(...layouts), plane: choice(...planeNames), turn: choice("Follow", "Upright"), square: squareRule,
    spacing: Array.isArray, position: value => value.length === 3,
  },
  outputs({ config, shapes, connected }) {
    const wired = connected.includes("guide"), free = !connected.some(key => key === "count" || key === "rows");
    const length = wired ? lengthOf(shapes.guide) : free && total(config.layout, config) <= limit ? total(config.layout, config) : "*";
    return { elements: array(element, length), index: array(number(), length) };
  },
  execute({ inputs, config, connected }) {
    const { elements } = arrange({ ...config, ...inputs, guide: connected.includes("guide") ? inputs.guide : undefined });
    return elements ? { elements, index: elements.map(({ index }) => index) } : null;
  },
  actions,
  display(context) {
    const { config, ports } = context, wired = ports.guide.connected, connected = Object.keys(ports).filter(key => ports[key].connected);
    const values = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)]));
    const guide = wired ? ports.guide.value : undefined, { plane, layout } = config;
    const made = arrange({ ...config, ...values, guide }), { fault, elements = [] } = made;
    const kind = made.kind ?? (ports.guide.shape?.fields ? "Path" : "Points");
    const flat = flatten[plane], places = elements.map(({ position }) => flat(position));
    const box = kind === "Path" && guide && bounds(guide), own = !wired;
    const all = [...places, ...(box ? [[box[0], box[1]], [box[2], box[3]]] : [])];
    const scales = scalesOf(all, own && connected.some(key => isUsed(kind, key)));
    const square = scales.includes(config.square) ? config.square : scales[0];
    const at = view({ ...paper, square }), shown = places.map(at.at);

    const middle = own && values.position && flat(originOf(values.position, plane));
    const arm = own && middle && elements.length ? armOf(kind, values) : null;
    const pins = [
      ...middle ? [{ at: at.at(middle), action: "move", cross: true, locked: connected.includes("position") }] : [],
      ...arm ? [{ at: at.at(middle.map((n, axis) => n + arm[axis])), action: "pull", locked: held(kind, connected) }] : [],
    ].filter(({ at: [x, y] }) => x > -6 && x < paper.width + 6 && y > -6 && y < paper.height + 6);

    const face = board({ ...paper, square, squares: scales }, p => {
      const { text, line, path: stroke } = p, [cx, cy] = [paper.width / 2, paper.height / 2], { axisInk } = instruments;
      const letters = axisLetters[plane];
      text(paper.width - 10, cy - 5, letters[0], axisInk[0], 12);
      text(cx + 9, plane === "Floor" ? paper.height - 7 : 15, letters[1], axisInk[plane === "Floor" ? 2 : 1], 12);
      if (kind === "Path" && guide) outline(p, guide, at, paper, accent);
      const note = fault ?? (made.kind && !elements.length && kind === "Path" && values.count >= 1 ? "The path has no length"
        : wired && !made.kind ? "No path or points" : null);
      if (note) return text(cx, cy - 8, note, instruments.ink, 14);
      const inside = ([x, y]) => x > -10 && x < paper.width + 10 && y > -10 && y < paper.height + 10;
      const seen = elements.filter((_, i) => inside(shown[i])), top = plane === "Floor" ? [0, 0, 1] : [0, 1, 0];
      const r = studs(p, shown.filter(inside), i => {
        const [u, v] = flat(transforms.direction(transforms.from({ rotation: seen[i].rotation }), top));
        return [u, -v];
      });
      const [a, b] = shown, gap = b && hypot(b[0] - a[0], b[1] - a[1]), from = (kind === "Ring" ? 6.5 : r) + 1.5, to = gap - r - 2;
      if (to - from > (kind === "Path" ? 14 : 5) && inside(a)) {
        const [u, v] = [(b[0] - a[0]) / gap, (b[1] - a[1]) / gap];
        const spot = (along, across) => [a[0] + u * along - v * across, a[1] + v * along + u * across];
        line(...spot(from, 0), ...spot(to, 0), instruments.ink, 1.3);
        stroke(`M${spot(to - 4, 3.2).join(" ")}L${spot(to, 0).join(" ")}L${spot(to - 4, -3.2).join(" ")}`, instruments.ink, 1.3);
      }
      const center = extentOf(shown).map(([low, high]) => (low + high) / 2);
      const label = i => {
        const [x, y] = shown[i], text = String(elements[i].order), wide = 3.6 * text.length, away = 2 * r + 9;
        const first = hypot(x - center[0], y - center[1]) > 1 ? atan2(y - center[1], x - center[0]) : PI;
        const spots = [0, 1, -1, 2, -2, 3, -3, 4].map(turn => {
          const angle = first + turn * PI / 4;
          return [x + (away + wide - 6) * Math.cos(angle), y + away * Math.sin(angle)];
        });
        const clear = ([u, v]) => u > wide + 5 && u < paper.width - wide - 5 && v > 10 && v < paper.height - 9 &&
          !pins.some(({ at }) => abs(at[0] - u) < wide + 8 && abs(at[1] - v) < 13) &&
          !(shown.length < 400 && shown.some(place => abs(place[0] - u) < wide + r + 1 && abs(place[1] - v) < r + 6));
        const spot = spots.find(clear);
        if (spot) p.text(spot[0], spot[1] + 4.5, text, instruments.ink, 12);
      };
      if (elements.length) label(0);
      if (elements.length > 1) label(elements.length - 1);
      for (const { at, ...options } of pins) pin(p, at, options);
    }, pins.filter(({ locked }) => !locked).map(({ at: [x, y], action }) => gp.div().absolute().left(x - side / 2).top(y - side / 2)
      .size(side).cursor("grab").onDrag(ui.action(action, { square }))));

    const used = key => isUsed(kind, key), jack = (key, part) => ui.ports(part, { input: key, role: used(key) ? "override" : "optional" });
    const single = (key, label, options) => jack(key, instruments.scaleField(context, key, label, {
      width: 232, inactive: !used(key), ...options,
    }));
    const [across, along, out] = !used("position") ? [null, null, null] : values.position?.length === 2 ? [0, 1, null] : plane === "Floor" ? [0, 2, 1] : [0, 1, 2];
    const strip = (label, key, options) => ui.select(key, { options, label, color: instruments.amber, wrap: false });
    const guided = !wired ? "Path or points" : !guide ? "—" : kind === "Path" ? "Path" : guide.length + (guide.length === 1 ? " point" : " points");
    return [ui.row([
      ui.column([
        ui.select("layout", { options: layouts, wrap: false, color: wired ? "#a9b4b7" : instruments.amber, locked: wired }),
        ui.ports(ui.row([name("Guide"), reading(167, guided, guide)]), { input: "guide" }),
        ui.column([
          single("count", kind === "Grid" ? "Columns" : "Count", { format: "integer", min: 0, max: limit }),
          single("rows", "Rows", { format: "integer", min: 0, max: limit }),
          single("radius", "Radius", { pitch: 10 }),
          single("angle", "Angle", { unit: "°", step: 1, pitch: 5 }),
        ], { gap: "joined" }),
        ui.column([
          letters(plane === "Floor" ? [0, 2] : [0, 1]),
          jack("spacing", ui.row([name("Spacing"), ...fields(context, "spacing", used("spacing") ? [0, kind === "Grid" ? 1 : null] : [null, null])])),
        ], { gap: "tight" }),
        jack("position", ui.column([
          ui.row([name("Position"), ...fields(context, "position", [across, along])]),
          ui.row([name(plane === "Floor" ? "Height" : "Depth"), ...fields(context, "position", [out])]),
        ])),
      ]),
      ui.column([
        ui.ports(face, { output: "elements" }),
        strip("Plane", "plane", planeNames),
        strip("Turn", "turn", ["Follow", "Upright"]),
        ui.ports(ui.field(stairs(elements.length), { label: "Index" }), { output: "index" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
