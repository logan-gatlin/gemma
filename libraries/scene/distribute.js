import { any, array, choice, gp, input, instruments, members, number, output, plural, points, rangeOf, readBuffer, transforms, ui, union, vector, vectors } from "@gemma/core";
import { bounds, drawing, path } from "@gemma/graphics";
import { board, fitted, outline, pin, pitch, scaleHeight, squareRule, view } from "@gemma/graphics/board.js";
import { copied, reachOf } from "./copies.js";
import { solidScreen } from "./copies-screen.js";
import { arrange, element, layouts, limit, lineOf, originOf, planeNames, sized, total } from "./layouts.js";
import { marker } from "./marker.js";
import { angles, home, lookAround } from "./orbit.js";
import { height, portrait, width } from "./portrait.js";
import { areasOf, solidsOf } from "./scatter.js";
import { geometry, objectShape } from "./shapes.js";
import { around } from "./surface.js";

const { abs, atan2, floor, hypot, max, min, PI, round, sqrt } = Math;
const paper = { width, height: height - scaleHeight }, accent = "#8fd0c0", ink = "#2b6a5e";
const keys = ["count", "rows", "spacing", "radius", "rotation", "position", "seed"];
const axisLetters = { Wall: ["X", "Y"], Floor: ["X", "Z"] };

const flatten = { Wall: ([x, y]) => [x, y], Floor: ([x, , z]) => [x, -z] };
const spin = (degrees, v) => transforms.direction(transforms.from({ rotation: degrees }), v);

function spotsOf(places, plane) {
  const from = places ? readBuffer(places, "position") : [], count = from.length / 3, [axis, sign] = plane === "Floor" ? [2, -1] : [1, 1];
  const [x, y] = [new Float64Array(count), new Float64Array(count)];
  for (let i = 0; i < count; i++) x[i] = from[3 * i], y[i] = sign * from[3 * i + axis];
  return { count, x, y };
}

const extentOf = ({ count, x, y }) => count ? [x, y].map(rangeOf) : [[0, 0], [0, 0]];

const roomFor = spare => [paper.width, paper.height].map(n => (n / 2 - 12 - spare) / pitch), least = spare => (18 + spare) / pitch;

function scaled(config, extent, wired) {
  if (wired || !extent) return fitted(config, extent && [extent[0][0], extent[1][0], extent[0][1], extent[1][1]], paper);
  const { squares } = instruments, room = roomFor(0), size = max(...extent.map(([low, high]) => high - low));
  const need = max(...extent.flatMap((range, axis) => range.map(n => abs(n) / room[axis])));
  const fit = squares.find(n => n >= need) ?? squares.at(-1);
  const scales = squares.filter(n => n >= fit && (n === fit || !size || size / n >= least(0)));
  return { square: scales.includes(config.square) ? config.square : scales[0], squares: scales };
}

const steps = n => max(0, floor(n) - 1) / 2;
function armOf(kind, { count, rows, items, spacing, radius, rotation }) {
  if (kind === "Ring") return floor(count) > 0 ? spin(rotation, [radius, 0]) : null;
  if (!(total(kind, { count, rows, items }) > 1)) return null;
  return spin(rotation, [steps(count) * (spacing[0] ?? spacing), kind === "Grid" ? -steps(rows) * (spacing[1] ?? spacing) : 0]);
}
const held = (kind, connected) => (kind === "Grid" ? ["spacing"] : [kind === "Ring" ? "radius" : "spacing", "rotation"])
  .every(key => connected.includes(key));

function drag({ start: { items, ...start }, connected, dx, dy, data: { square } }) {
  const now = { ...start, ...connected.includes("items") && { items } };
  if (!dx && !dy || [...keys, "items"].some(key => now[key] === null)) return null;
  Object.assign(now, sized(start.layout, now));
  const unit = square / pitch, at = position => flatten[start.plane](originOf(position, start.plane));
  const boxOf = settings => extentOf(spotsOf(arrange({ ...settings, position: [0, 0, 0] }), start.plane));
  const [full, room] = [0, 1].map(spare => roomFor(spare).map(n => n * square));
  return { now, unit, by: [dx * unit, -dy * unit], middle: at(now.position), boxOf, room, full };
}

const actions = {
  look: lookAround,
  move(event) {
    const { start, settled, data: { square } } = event, dragged = drag(event);
    if (!dragged) return {};
    const { now, unit, by, middle, boxOf, room, full } = dragged, box = boxOf(now), position = [...start.position];
    const [x, y] = middle.map((n, axis) => {
      if (!by[axis]) return n;
      const [low, high] = box[axis], to = n + by[axis], limited = (from, end) => settled(max(from, min(end, to)), unit);
      if (high - low < 2 * room[axis]) return limited(-room[axis] - low, room[axis] - high);
      return high - low > 2 * full[axis] ? limited(-room[axis], room[axis]) : n;
    });
    position[0] = x;
    position[start.plane === "Floor" ? 2 : 1] = start.plane === "Floor" ? 0 - y : y;
    return { position, square };
  },
  pull(event) {
    const { config, start, connected, settled, turned, data: { square } } = event, kind = start.layout, dragged = drag(event);
    const from = dragged && armOf(kind, dragged.now);
    if (!from) return {};
    const { now, unit, by, middle, boxOf, room } = dragged, to = from.map((n, axis) => {
      const most = room[axis] - abs(middle[axis]), next = n + by[axis];
      return most > 0 ? max(-most, min(most, next)) : next;
    });
    const [columns, rows] = [steps(now.count), steps(now.rows)], next = {};
    if (kind === "Grid") {
      const [x, y] = spin(-now.rotation, to), [across, down] = start.spacing;
      next.spacing = [columns ? x / columns : across, rows ? -y / rows : down];
    } else {
      const length = kind === "Ring" ? now.radius : now.spacing[0] ?? now.spacing, sign = length < 0 ? -1 : 1;
      if (!connected.includes("rotation")) next.rotation = turned(atan2(sign * to[1], sign * to[0]) * 180 / PI, config.rotation);
      const [along] = spin(-(next.rotation ?? now.rotation), to);
      if (kind === "Ring") next.radius = along;
      else next.spacing = [along / columns, start.spacing[1]];
    }
    const box = boxOf({ ...now, ...next }), size = max(...box.map(([low, high]) => high - low));
    const most = min(...box.flatMap(([low, high], axis) => [low < 0 ? (room[axis] + middle[axis]) / -low : 1, high > 0 ? (room[axis] - middle[axis]) / high : 1]));
    const smallest = size ? least(2) * square / size : 0;
    if (most < smallest) return {};
    const fit = max(min(1, most), smallest), fine = (n, count) => settled(n * fit, unit / max(1, count));
    if (kind === "Ring") next.radius = fine(next.radius, 1);
    else next.spacing = [columns ? fine(next.spacing[0], columns) : next.spacing[0], kind === "Grid" && rows ? fine(next.spacing[1], rows) : next.spacing[1]];
    return { ...next, square };
  },
};

const inside = (x, y) => x > -10 && x < paper.width + 10 && y > -10 && y < paper.height + 10;
function squares({ count, x, y }, size) {
  const at = n => (n - size / 2).toFixed(1), square = `h${size}v${size}h${-size}Z`, list = [];
  for (let i = 0; i < count; i++) if (inside(x[i], y[i])) list.push(`M${at(x[i])} ${at(y[i])}${square}`);
  return list;
}
function runs({ count, x, y }) {
  const { width, height } = paper, marks = new Uint8Array(width * height), list = [];
  for (let i = 0; i < count; i++) {
    const [left, top] = [round(x[i]) - 1, round(y[i]) - 1];
    for (let v = max(0, top); v < min(height, top + 3); v++) for (let u = max(0, left); u < min(width, left + 3); u++) marks[v * width + u] = 1;
  }
  for (let v = 0; v < height; v++) for (let u = 0, from; u < width; u++) {
    if (!marks[v * width + u]) continue;
    for (from = u; u < width && marks[v * width + u];) u++;
    list.push(`M${from} ${v}h${u - from}v1.3h${from - u}Z`);
  }
  return list;
}

function studs({ draw, path: stroke }, spots, tipOf, gap) {
  const { count, x: across, y: down } = spots;
  if (!count) return 0;
  let near = gap || Infinity;
  if (!gap) for (let i = 1; i < count; i++) near = min(near, hypot(across[i] - across[i - 1], down[i] - down[i - 1]) || near);
  if (count > 400) {
    const list = count > 10_000 ? runs(spots) : squares(spots, near > 3 ? 2 : 1.4);
    for (let i = 0; i < list.length; i += 1600) draw.path(list.slice(i, i + 1600).join(""), { fill: ink, nonzero: true });
    return 1;
  }
  const r = max(1.4, min(4.6, near * 0.21)), at = (x, y) => gp.point([x, y]);
  let bodies = "";
  across.forEach((x, i) => {
    const y = down[i];
    if (!inside(x, y)) return;
    const [u, v] = tipOf(i), length = hypot(u, v), reach = r * (1 + 0.95 * length);
    if (length < 0.1) return bodies += gp.oval([x, y], r);
    const [cos, sin] = [r / reach, Math.sqrt(1 - (r / reach) ** 2)], [a, b] = [u / length, v / length];
    const side = sign => at(x + r * (a * cos - sign * b * sin), y + r * (b * cos + sign * a * sin));
    bodies += `M${at(x + a * reach, y + b * reach)}L${side(1)}A${r} ${r} 0 1 1 ${side(-1)}Z`;
  });
  draw.path(bodies, { fill: ink });
  if (r > 3) stroke(bodies, "#ffffffb0", 0.8);
  return r;
}

const guidedBy = ["Path", "Scatter"];
const isFree = ({ config }) => !guidedBy.includes(config.layout);
const isSolid = kind => !!(kind.mesh || kind.fields?.geometry || kind.items && members(kind.items).every(isSolid));
const nameOf = guide => guide.mesh ? "Mesh" : solidsOf(guide) ? plural([guide].flat().length, "object") : guide.layers ? "Drawing" : "Path";

function covered(solids, places, view) {
  const things = solids.map(({ mesh, placement }) => ({ geometry: mesh, placement, material: { tint: [0.13, 0.27, 0.26, 1] } })), box = reachOf(things);
  if (!places || !box) return null;
  const size = min(0.08, 1.6 / sqrt(max(1, places.length))) * max(...box.map(([low, high]) => high - low));
  const marks = places.length ? [{ ...copied(marker(size), places, "Origin").copies, material: { tint: [0.6, 1, 0.85, 1] } }] : [];
  return portrait([...things, ...marks], view);
}

export default {
  name: "Distribute",
  description: "Places on a line, a ring, a grid or a path, or all over a shape, as many as you say or one for each item of a list",
  tags: ["ring", "grid", "cloner", "copies", "clone", "array", "scatter", "repeat", "layout", "line", "seed", "circle", "radial", "path", "random",
    "sprinkle", "surface", "area", "fill", "mesh", "position", "order", "index", "elements", "items", "list", "wall", "gallery", "2d", "3d",
    "distribute points on faces"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <circle cx="9" cy="9" r="6" stroke-opacity=".45"/><g fill="currentColor" stroke="none"><circle cx="15" cy="9" r="2.1"/><circle cx="9" cy="3" r="2.1"/><circle cx="3" cy="9" r="2.1"/><circle cx="9" cy="15" r="2.1"/></g>
  </svg>`,
  inputs: {
    guide: input(union(path(), drawing(), geometry, objectShape, array(objectShape)), null, "The path to follow, or the shape to fill."),
    items: input(array(any()), null, "Makes one place for each item of this list, instead of a set number.", { role: "override" }),
    count: input(number(), 5, "How many places there are, or how many in each row of a grid."),
    rows: input(number(), 5, "How many rows the grid has."),
    radius: input(number(), 200, "How large the ring is."),
    rotation: input(number(), 0, "How far the whole pattern is turned, in degrees."),
    spacing: input(union(number(), vector(2)), [120, 120], "How far apart the places are."),
    position: input(union(vector(2), vector(3)), [0, 0, 0], "Where the middle of the pattern lies."),
    seed: input(number(), 0, "Each number gives a different random pattern."),
  },
  when: {
    guide: ({ config }) => guidedBy.includes(config.layout),
    count: ({ config, connected }) => config.layout === "Grid" || !connected.includes("items"),
    rows: ({ config, connected }) => config.layout === "Grid" && !connected.includes("items"),
    radius: ({ config }) => config.layout === "Ring",
    spacing: ({ config }) => ["Line", "Grid"].includes(config.layout),
    rotation: isFree, position: isFree,
    seed: ({ config }) => config.layout === "Scatter",
  },
  config: { layout: "Grid", plane: "Wall", turn: "Follow", square: 100, view: home },
  view: ["square", "view"],
  validate: {
    layout: choice(...layouts), plane: choice(...planeNames), turn: choice("Follow", "Upright"), square: squareRule, view: angles,
    spacing: vector(2), position: vector(3),
  },
  labels: ({ config }) => ({ inputs: { count: config.layout === "Grid" ? "Columns" : "Count" } }),
  outputs({ config, connected }) {
    const known = !guidedBy.includes(config.layout) && !connected.some(key => ["items", "count", "rows"].includes(key));
    const count = known && total(config.layout, config) <= limit ? total(config.layout, config) : "*";
    return { places: output(points(element.fields, element.name, count), "The places in order.") };
  },
  execute: ({ inputs: { items, ...inputs }, config, connected }) => ({ places: arrange({ ...config, ...inputs, ...connected.includes("items") && { items } }) }),
  preview({ inputs: { guide }, outputs: { places }, config: { layout, view } }) {
    const solids = layout === "Scatter" && guide && solidsOf(guide);
    return solids ? covered(solids, places, view) : null;
  },
  actions,
  display(context) {
    const { config, ports, preview, error } = context, { layout, plane } = config, connected = Object.keys(ports).filter(key => ports[key].connected);
    const guided = guidedBy.includes(layout), scattered = layout === "Scatter";
    const values = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)]));
    const { items } = ports;
    if (items.connected) values.items = items.value;
    const guide = guided ? ports.guide.value : null, solid = scattered && ports.guide.connected && (guide ? !!solidsOf(guide) : members(ports.guide.shape).every(isSolid));
    const made = context.outputs.places;
    Object.assign(values, sized(layout, values));
    const flat = flatten[plane], places = spotsOf(solid ? null : made, plane), { count } = places, own = count > 0 && extentOf(places);
    const box = guide && !solidsOf(guide) && bounds(guide), sides = box && [[box[0], box[2]], [box[1], box[3]]];
    const extent = around([sides, own]);
    const sheet = { ...paper, ...scaled(config, extent, !guided && connected.some(key => key !== "items")) }, { square } = sheet;
    const at = view(sheet), [wide, , , tall, left, top] = at.matrix;
    const shown = { count, x: places.x.map(n => left + n * wide), y: places.y.map(n => top + n * tall) }, spot = i => [shown.x[i], shown.y[i]];

    const middle = !guided && values.position && flat(originOf(values.position, plane));
    const arm = middle && count ? armOf(layout, values) : null;
    const pins = [
      ...middle ? [{ at: at.at(middle), action: "move", cross: true, locked: connected.includes("position") }] : [],
      ...arm ? [{ at: at.at(vectors.plus(middle, arm)), action: "pull", locked: held(layout, connected) }] : [],
    ].filter(({ at: [x, y] }) => x > -6 && x < paper.width + 6 && y > -6 && y < paper.height + 6);

    const note = !made ? "—" : guide && !count && values.count >= 1 && (scattered ? "The area is 0" : "The path has no length");
    const face = solid ? solidScreen(preview, { error }) : board({ ...sheet, note }, p => {
      const { text, line, path: stroke } = p, [cx, cy] = [paper.width / 2, paper.height / 2], { axisInk } = instruments;
      const letters = axisLetters[plane];
      text(letters[0], paper.width - 10, cy - 5, axisInk[0], 12);
      text(letters[1], cx + 9, plane === "Floor" ? paper.height - 7 : 15, axisInk[plane === "Floor" ? 2 : 1], 12);
      if (guide) for (const path of scattered ? areasOf(guide) : [lineOf(guide)]) outline(p, path, at, paper, accent);
      const turns = made && readBuffer(made, "rotation"), ahead = plane === "Floor" ? [0, 0, 1] : [0, 1, 0];
      const r = studs(p, shown, i => {
        const [u, v] = flat(transforms.direction(transforms.from({ rotation: [...turns.subarray(3 * i, 3 * i + 3)] }), ahead));
        return [u, -v];
      }, scattered && 0.8 * sqrt(extentOf(shown).reduce((area, [low, high]) => area * (high - low), 1 / count)));
      if (scattered) return;
      const [a, b] = [spot(0), spot(1)], gap = count > 1 && hypot(b[0] - a[0], b[1] - a[1]), from = (layout === "Ring" ? 6.5 : r) + 1.5, to = gap - r - 2;
      if (to - from > (guided ? 14 : 5) && inside(...a)) {
        const [u, v] = [(b[0] - a[0]) / gap, (b[1] - a[1]) / gap];
        const beside = (along, across) => [a[0] + u * along - v * across, a[1] + v * along + u * across];
        line(...beside(from, 0), ...beside(to, 0), instruments.ink, 1.3);
        stroke(gp.trail([beside(to - 4, 3.2), beside(to, 0), beside(to - 4, -3.2)]), instruments.ink, 1.3);
      }
      const center = extentOf(shown).map(([low, high]) => (low + high) / 2), written = [];
      const label = i => {
        const [x, y] = spot(i), text = String(i), wide = 3.6 * text.length, away = 2 * r + 9;
        const first = hypot(x - center[0], y - center[1]) > 1 ? atan2(y - center[1], x - center[0]) : PI;
        const spots = [0, 1, -1, 2, -2, 3, -3, 4].map(turn => {
          const angle = first + turn * PI / 4;
          return [x + (away + wide - 6) * Math.cos(angle), y + away * Math.sin(angle)];
        });
        const clear = ([u, v]) => u > wide + 5 && u < paper.width - wide - 5 && v > 10 && v < paper.height - 9 &&
          !pins.some(({ at }) => abs(at[0] - u) < wide + 8 && abs(at[1] - v) < 13) &&
          !written.some(([x, y, half]) => abs(x - u) < wide + half + 6 && abs(y - v) < 14) &&
          !(count < 400 && shown.x.some((x, i) => abs(x - u) < wide + r + 1 && abs(shown.y[i] - v) < r + 6));
        const free = spots.find(clear);
        if (!free) return;
        p.text(text, free[0], free[1] + 4.5, instruments.ink, 12);
        written.push([...free, wide]);
      };
      if (count) label(0);
      if (count > 1) label(count - 1);
      for (const { at, ...options } of pins) pin(p, at, options);
    }, pins.map(({ at, action, locked }) => instruments.grip(at, !locked && action, { square })));

    return [ui.row([
      ui.column([
        ui.select("layout", { options: layouts }),
        ui.ports(ui.readout(guide && nameOf(guide), { width: 254 }), { input: "guide" }),
        ui.ports(ui.readout(items.value && plural(items.value.length, "item") + (made ? ` → ${plural(made.length, "place")}` : "")), { input: "items" }),
        ui.number("count", { format: "integer", min: 0, max: limit }),
        ui.number("rows", { format: "integer", min: 0, max: limit }),
        ui.number("radius"),
        ui.number("rotation", { unit: "°", step: 1 }),
        ui.vector("spacing", ["X", plane === "Floor" ? "Z" : "Y"], { step: 1, used: layout === "Grid" ? 2 : 1 }),
        ui.vector("position", ["X", "Y", "Z"], { step: 1, from: values.position?.length === 2 ? originOf(values.position, plane) : [] }),
        ui.number("seed", { format: "integer" }),
      ]),
      ui.column([
        ui.ports(face, { output: "places" }),
        ui.select("plane", { options: planeNames, label: "Plane", unused: solid && config.turn === "Upright" }),
        ui.select("turn", { options: ["Follow", "Upright"], label: "Turn", unused: scattered && !!guide && !solid }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
