import { gp, instruments, ui } from "@gemma/core";
import { boundsOf } from "./elements.js";
import { blend } from "./run-sheet.js";

const width = 234, height = 216;
const plot = { x: 5, y: 5, w: width - 10, h: height - 32 };
const levels = 24, haze = 0.54;

const exact = n => Math.round(n * 1e15) / 1e15;
export function directionOf(angle, tilt) {
  const [a, t] = [angle, tilt].map(degrees => degrees * Math.PI / 180);
  return [exact(Math.cos(a) * Math.cos(t)), exact(Math.sin(a) * Math.cos(t)), exact(Math.sin(t))];
}

const nice = n => {
  n = Math.max(1e-6, Math.min(1e12, n));
  const base = 10 ** Math.floor(Math.log10(n));
  return base * [1, 1.5, 2, 3, 4, 5, 7.5, 10].find(step => step * base >= n * (1 - 1e-9));
};
const near = n => Math.max(-1e5, Math.min(1e5, n)) || 0;
const dot = (a, b) => a[0] * b[0] + a[1] * b[1];

const views = [
  { name: "XY", right: [0, 1], up: [1, 1], through: 2 },
  { name: "XZ", right: [0, 1], up: [2, -1], through: 1 },
  { name: "ZY", right: [2, 1], up: [1, 1], through: 0 },
];
function viewOf(places, field) {
  const box = boundsOf(places), span = box.map(([min, max]) => max - min);
  const view = views.reduce((best, view) => span[view.through] < span[best.through] ? view : best);
  const flat = ([axis, sign]) => sign * (box[axis][0] + span[axis] / 2);
  const extent = Math.max(span[view.up[0]], span[view.right[0]] * plot.h / plot.w) / 2;
  const half = nice(extent > 0 ? extent * 1.3 : Math.max(5, (Math.abs(field?.reach ?? 0) + (field?.soft ?? 0)) * 1.1)), step = half / 4;
  const middle = [view.right, view.up].map(axis => Math.round(flat(axis) / step) * step);
  const scale = plot.h / 2 / half;
  return {
    ...view, half, middle, scale, depth: box[view.through][0] + span[view.through] / 2,
    flatten: at => [view.right[1] * at[view.right[0]], view.up[1] * at[view.up[0]]],
    screen: ([u, v]) => [plot.w / 2 + near((u - middle[0]) * scale), plot.h / 2 - near((v - middle[1]) * scale)],
  };
}

function sectionOf(field, view) {
  const center = view.flatten(field.center), below = view.depth - field.center[view.through];
  if (!field.normal) {
    const at = far => far > Math.abs(below) ? Math.sqrt(far * far - below * below) : 0;
    return { center, below, at, slope: 1 };
  }
  const flat = view.flatten(field.normal), slope = Math.hypot(...flat), rise = field.normal[view.through];
  return { center, below, slope, rise, way: slope > 1e-9 ? flat.map(n => n / slope) : null,
    at: far => (far - rise * below) / slope };
}

const distanceTo = ({ soft, smooth }, share) => soft * (1 - (smooth ? 0.5 - Math.sin(Math.asin(1 - 2 * share) / 3) : share));

function paintField({ draw, trace, path }, field, view, section, weightAt) {
  const { amber } = instruments;
  const wash = share => amber + Math.round(255 * share).toString(16).padStart(2, "0");
  const steps = field.soft > 0 ? levels : 1;
  const bands = Array.from({ length: steps }, (_, i) => ({
    away: field.soft > 0 ? distanceTo(field, (i + 0.5) / steps) : 0,
    color: wash(1 - (1 - haze * (i + 1) / steps) / (1 - haze * i / steps)),
  }));
  if (field.normal && !section.way) {
    const at = [...field.center];
    at[view.through] = view.depth;
    draw.rect(0, 0, plot.w, plot.h, { fill: wash(haze * weightAt(at)) });
    return;
  }
  if (field.normal) {
    const [u, v] = [section.way[0], -section.way[1]], long = 400;
    const offset = dot(section.way, section.center.map((n, i) => n - view.middle[i]));
    const across = far => {
      const t = far === null ? -long : Math.max(-long, Math.min(long, (offset + section.at(far)) * view.scale)), x = plot.w / 2 + u * t, y = plot.h / 2 + v * t;
      return [[x - v * long, y + u * long], [x + v * long, y - u * long]].map(point => point.map(n => Math.round(n * 100) / 100).join(" "));
    };
    for (const { away, color } of bands) {
      const [a, b] = across(field.reach + away), [c, d] = across(field.edge ? field.reach - away : null);
      if (away || !field.edge) draw.path(`M${a}L${b}L${d}L${c}Z`, { fill: color });
    }
    if (field.soft) {
      path("M" + across(field.reach + field.soft).join("L"), "#b8dfdfaa", 1);
      if (field.edge) path("M" + across(field.reach - field.soft).join("L"), "#b8dfdfaa", 1);
    }
    trace("M" + across(field.reach).join("L"), amber, 1.6);
    return;
  }
  const radius = far => near(section.at(far) * view.scale), [x, y] = view.screen(section.center);
  for (const { away, color } of bands) {
    const outer = radius(field.reach + away), inner = field.edge ? radius(field.reach - away) : 0;
    if (outer <= inner) continue;
    if (inner > 0) draw.circle(x, y, outer, { stroke: color, strokeWidth: outer - inner });
    else draw.circle(x, y, outer, { fill: color });
  }
  if (field.soft) for (const sign of field.edge ? [1, -1] : [1]) {
    const r = radius(field.reach + sign * field.soft);
    if (r > 0) draw.circle(x, y, r + 0.5, { stroke: "#b8dfdfaa", strokeWidth: 1 });
  }
  const front = radius(field.reach);
  if (front > 0) for (const [color, w] of [[amber + "25", 4.6], [amber, 1.6]])
    draw.circle(x, y, front + w / 2, { stroke: color, strokeWidth: w });
}

function paintBlips({ draw }, view, places, weights, chosen) {
  const { mint } = instruments, shades = 16, groups = new Map(), crowd = places.length > 400;
  const add = (share, d) => {
    const level = share == null ? -1 : Math.round(share * shades);
    groups.set(level, (groups.get(level) ?? "") + d);
  };
  const r = crowd ? 1.7 : Math.max(2, Math.min(5, 34 / Math.sqrt(places.length)));
  if (crowd) {
    const cells = new Map(), pitch = 4;
    places.forEach((at, i) => {
      if (!at) return;
      const [x, y] = view.screen(view.flatten(at)).map(n => Math.floor(n / pitch)), key = x + " " + y;
      const cell = cells.get(key);
      if (!cell) cells.set(key, [x, y, weights?.[i]]);
      else if (weights) cell[2] = Math.max(cell[2], weights[i]);
    });
    for (const [x, y, share] of cells.values()) add(share, `M${x * pitch} ${y * pitch}h3v3h-3Z`);
  } else places.forEach((at, i) => {
    if (!at) return;
    const [x, y] = view.screen(view.flatten(at)).map(n => Math.round(n * 10) / 10);
    add(weights?.[i], `M${x - r} ${y}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1${-2 * r} 0Z`);
  });
  for (const [level, d] of [...groups].sort(([a], [b]) => a - b)) {
    const share = Math.max(0, level) / shades;
    if (share > 0.3 && !crowd) draw.path(d, { stroke: mint + Math.round(90 * share).toString(16).padStart(2, "0"), strokeWidth: 3.5 });
    draw.path(d, { fill: level < 0 ? "#3a4c4f" : blend("#47605f", "#8ffbdc", share) });
  }
  if (places.length < 2 || !places[chosen]) return;
  const [x, y] = view.screen(view.flatten(places[chosen]));
  if (crowd) draw.circle(x, y, 3, { fill: blend("#47605f", "#8ffbdc", weights?.[chosen] ?? 0) });
  draw.circle(x, y, r + 4, { stroke: "#0c1517", strokeWidth: 3.4 });
  draw.circle(x, y, r + 4, { stroke: instruments.ivory, strokeWidth: 1.4 });
}

function paintWeights({ text }, view, places, weights) {
  if (places.length > 8) return;
  const taken = [];
  places.forEach((at, i) => {
    if (!at || weights[i] == null) return;
    const [x, y] = view.screen(view.flatten(at));
    if (x < 14 || x > plot.w - 14 || y < 10 || y > plot.h - 4 || taken.some(([a, b]) => Math.abs(a - x) < 27 && Math.abs(b - y) < 24)) return;
    taken.push([x, y]);
    text(x, y + (y < 26 ? 19 : -11), String(Math.round(weights[i] * 100) / 100), instruments.ivory, 11);
  });
}

export function radar({ field, places, weights, chosen, fault, weightAt, free }) {
  const { face, ivory, low, grid, formatNumber } = instruments, found = places.filter(Boolean);
  const view = viewOf(found.length < 2 && field ? [field.center, ...found] : found, field), section = field && sectionOf(field, view);
  const short = n => formatNumber("default", n, { compact: true }).text;

  const glass = face(width, height, p => {
    p.well(0, 0, width, height);
    p.text(10, height - 9, view.name, low, 11.5, "start", 30);
    const from = 75, long = 60, bars = 20;
    for (let i = 0; i < bars; i++) {
      const share = Math.round(255 * haze * (1 - i / (bars - 1))).toString(16).padStart(2, "0");
      p.draw.rect(from + i * long / bars, height - 18, long / bars, 9, { fill: instruments.amber + share });
    }
    p.text(from - 6, height - 9, "1", low, 11.5, "end");
    p.text(from + long + 6, height - 9, "0", low, 11.5, "start");
    p.text(width - 10, height - 9, "Grid " + short(view.half / 2), low, 11.5, "end", 60, false);
  });

  const picture = face(plot.w, plot.h, p => {
    const step = view.half / 2;
    let lines = "";
    for (let i = -4; i <= 4; i++) {
      const [x, y] = view.screen(view.middle.map(n => (Math.round(n / step) + i) * step)).map(n => Math.round(n * 10) / 10);
      if (x >= 0 && x <= plot.w) lines += `M${x} 0V${plot.h}`;
      if (y >= 0 && y <= plot.h) lines += `M0 ${y}H${plot.w}`;
    }
    p.path(lines, grid, 0.8);
    if (section) paintField(p, field, view, section, weightAt);
    paintBlips(p, view, places, weights, chosen);
    paintWeights(p, view, places, weights);
    if (fault) p.text(plot.w / 2, plot.h / 2 + 4, fault, ivory, 12.5);
  });

  const root = gp.div().sizeFull().relative().child(glass)
    .child(gp.div().absolute().left(plot.x).top(plot.y).size(plot.w, plot.h).overflowHidden().child(picture));
  if (section) mountHandles(root, field, view, section, free);
  return ui.fixed(width, height, root);
}
radar.weight = 0.5;

const knob = 22;
function mountHandles(root, field, view, section, free) {
  const { amber, face } = instruments;
  const hub = view.screen(section.center), way = section.way ?? (field.normal ? null : [1, 0]);
  const world = knob / view.scale;
  const mount = ([x, y], action) => root.child(gp.div().absolute().left(plot.x + x - knob / 2).top(plot.y + y - knob / 2)
    .size(knob).rounded(knob / 2).hover({ bg: "#ffb45c26" }).cursor("grab").onDrag(action));
  const distance = section.at(field.reach), shown = Math.abs(distance) * view.scale < 18 ? 18 / view.scale : Math.abs(distance);
  const side = distance < 0 && shown === -distance ? -1 : 1;
  const grip = way && (free.reach || free.angle) && way.map(n => n * side * shown);
  const inside = ([x, y]) => [Math.max(8, Math.min(plot.w - 8, x)), Math.max(8, Math.min(plot.h - 8, y))];
  const front = grip && view.screen(section.center.map((n, i) => n + grip[i])), tip = front && inside(front), seat = inside(hub);
  const outer = way && section.at(field.reach + field.soft);
  const direction = field.normal ? way : [Math.SQRT1_2, Math.SQRT1_2];
  const rim = direction && view.screen(section.center.map((n, i) => n + outer * direction[i]));
  if (rim && field.normal) {
    rim[0] -= direction[1] * 27;
    rim[1] -= direction[0] * 27;
  }
  const square = rim && inside(rim);
  if (square && [seat, tip].some(pt => pt && Math.hypot(square[0] - pt[0], square[1] - pt[1]) < 17)) {
    square[1] += square[1] < plot.h / 2 ? 22 : -22;
  }
  const lit = (at, shown) => at.every((n, i) => Math.abs(n - shown[i]) < 1) ? "" : "80";
  root.child(gp.div().absolute().left(plot.x).top(plot.y).size(plot.w, plot.h).overflowHidden().child(face(plot.w, plot.h, ({ draw, line }) => {
    if (square && free.soft) {
      draw.rect(square[0] - 5, square[1] - 5, 10, 10, { radius: 2, fill: "#152727", stroke: "#d6ffff" + lit(rim, square), strokeWidth: 1.8 });
    }
    if (tip) line(...seat, ...tip, amber + "a0", 1.2);
    const [x, y] = free.center ? seat : hub, color = amber + (free.center ? lit(hub, seat) : "");
    for (const [dx, dy] of [[1, 0], [0, 1]]) line(x - 8 * dx, y - 8 * dy, x + 8 * dx, y + 8 * dy, color, 1.3);
    if (free.center) draw.circle(x, y, 5.2, { fill: "#142326", stroke: color, strokeWidth: 1.6 });
    if (tip) {
      const shade = lit(front, tip);
      draw.circle(...tip, 6, { fill: "#142326" });
      draw.circle(...tip, 4.8, { fill: gp.linear("#ffd9a4" + shade, amber + shade) });
    }
  })));
  const { right, up, through } = view;
  if (square && free.soft) mount(square, ui.action("soften", {
    world, direction, outer, reach: field.reach, below: section.below, slope: section.slope, round: !field.normal,
  }));
  if (free.center) mount(seat, ui.action("center", { right, up, world }));
  if (tip) mount(tip, ui.action("front", {
    right, up, through, world, grip, side, distance, free,
    slope: section.slope, rise: section.rise ?? 0, below: section.below, round: !field.normal,
  }));
}

function settle(value, world) {
  const step = 10 ** Math.round(Math.log10(world / knob));
  return Number((Math.round(value / step) * step).toPrecision(12));
}

export function pullCenter({ start, dx, dy, data: { right, up, world } }) {
  const center = [...start.center];
  for (const [[axis, sign], move] of [[right, dx], [up, -dy]])
    if (move) center[axis] = settle((center[axis] ?? 0) + sign * move * world, world);
  return { center };
}

export function pullFront({ dx, dy, data }) {
  const { right, up, through, world, grip, side, distance, slope, rise, below, round, free } = data;
  if (!dx && !dy) return {};
  const held = Math.hypot(...grip), pulled = [grip[0] + dx * world, grip[1] - dy * world], length = Math.hypot(...pulled);
  if (round) {
    return { reach: settle(Math.hypot(Math.max(0, distance + length - held), below), world) };
  }
  const next = {};
  const travel = free.angle ? side * (length - held) : side * dot([dx * world, -dy * world], grip) / held;
  if (free.reach) next.reach = settle((distance + travel) * slope + rise * below, world);
  if (free.angle && length > 0) {
    const normal = [0, 0, 0];
    normal[right[0]] = right[1] * side * pulled[0] / length * slope;
    normal[up[0]] = up[1] * side * pulled[1] / length * slope;
    normal[through] = rise;
    const degrees = n => Math.round(n * 180 / Math.PI) || 0;
    next.tilt = degrees(Math.asin(Math.max(-1, Math.min(1, normal[2]))));
    if (Math.hypot(normal[0], normal[1]) > 1e-9) next.angle = degrees(Math.atan2(normal[1], normal[0]));
  }
  return next;
}

export function pullSoft({ start, dx, dy, data }) {
  const { world, direction, outer, reach, below, slope, round } = data;
  const travel = dot([dx, -dy], direction) * world;
  if (!travel) return {};
  const next = round ? Math.hypot(Math.max(0, outer + travel), below) - reach : start.soft + travel * slope;
  return { soft: Math.max(0, settle(next, world)) };
}
