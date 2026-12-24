import { array, input, instruments, integer, number, ui } from "@gemma/core";
import { Face, Surface } from "./surface.js";
import { home } from "./viewer.js";
import { path, polygon, segments, straight } from "@gemma/graphics";
import { glassWidth, grasp, paintSolid, sight, solidGlass, turnGlass } from "./solid-view.js";
import { capId, extrude, kept, sections, wallId } from "./solids.js";
import { fits } from "./trace.js";

const { ceil, floor, hypot, log, log10, max, min, round } = Math;

const example = { contours: [polygon({ width: 255, height: 255, sides: 6, corner: 18 })] };
const solids = kept(extrude, 2);
const shown = divisions => min(divisions, 16);

function faultOf(path, section) {
  if (!path) return "Too large";
  if (section.box) return null;
  return path.contours.some(contour => contour.closed) ? "The area is 0" : "The path is open";
}

function reachOf([, , width, height], depth) {
  const flat = 0.55 * hypot(width, height), whole = hypot(width, height, depth) / 2;
  return flat * 1.5 ** max(0, ceil(log(whole / flat) / log(1.5) - 1e-9));
}
const lookAt = (view, [left, bottom, width, height], depth) =>
  sight(view, [left + width / 2, bottom + height / 2, 0], reachOf([left, bottom, width, height], depth));

function along({ right, up, scale }) {
  const across = [right[2], -up[2]], long = hypot(...across);
  return long < 0.15 ? null : { way: across.map(n => n / long), unit: long * scale };
}

function caliper(look, [left, bottom, width, height], depth) {
  const axis = along(look);
  if (!axis) return null;
  const { at, toward } = look, edges = [];
  for (const [a, x] of [[-1, left], [1, left + width]]) for (const [b, y] of [[-1, bottom], [1, bottom + height]])
    if (a * toward[0] > 0 !== b * toward[1] > 0) edges.push([at([x, y, -depth / 2]), at([x, y, depth / 2])]);
  if (!edges.length) return null;
  const [back, front] = edges.reduce((low, edge) => edge[0][1] + edge[1][1] > low[0][1] + low[1][1] ? edge : low);
  const { way } = axis, [cx, cy] = at([left + width / 2, bottom + height / 2, 0]);
  let out = [way[1], -way[0]];
  if (out[0] * (back[0] + front[0] - 2 * cx) + out[1] * (back[1] + front[1] - 2 * cy) < 0) out = out.map(n => -n);
  const beside = ([x, y], far, on = 0) => [x + out[0] * far + way[0] * on, y + out[1] * far + way[1] * on];
  return { back, front, beside, ends: [beside(back, 9, -11), beside(front, 9, 11)] };
}

function measured({ path, text }, { back, front, beside, ends }, free) {
  const { ivory, low } = instruments, line = points => "M" + points.map(at => at.map(n => n.toFixed(2)).join(" ")).join("L");
  path(line([beside(back, 5), beside(back, 13)]) + line([beside(front, 5), beside(front, 13)]) +
    line(free ? ends : [beside(back, 9), beside(front, 9)]), low, 1);
  const [x, y] = beside([(back[0] + front[0]) / 2, (back[1] + front[1]) / 2], 22);
  text(x, y + 4, "D", ivory, 12);
}

const pull = side => ({ start, inputs, connected, dx, dy, shift }) => {
  const path = connected.includes("path") ? inputs.path : example;
  const box = path && sections(path, start.divisions).box, axis = box && along(lookAt(start.view, box, start.depth));
  if (!axis || !dx && !dy) return {};
  const travel = (dx * axis.way[0] + dy * axis.way[1]) * grasp / axis.unit * (shift ? 0.1 : 1);
  const step = 10 ** floor(log10((shift ? 0.2 : 2) / axis.unit));
  return { depth: Number((max(0, round((start.depth + 2 * side * travel) / step)) * step).toPrecision(12)) };
};

export default {
  name: "Extrude",
  description: "Give a filled path a depth",
  tags: ["3d", "geometry", "solid", "path", "outline", "shape", "depth", "thickness", "prism", "hole", "surface", "mesh", "face"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 7.2H10V15.6H1.8ZM1.8 7.2 6.6 2.4H15.6V10.8L10 15.6M10 7.2 15.6 2.4"/>
  </svg>`,
  inputs: { path: path(), depth: input(number(), 100) },
  outputs: { mesh: Surface, faces: array(Face) },
  config: { divisions: 16, view: home },
  validate: {
    divisions: integer({ min: 1, max: 32 }),
    view: v => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) && Math.abs(v[1]) <= 90,
  },
  execute({ inputs: { path, depth }, config: { divisions } }) {
    if (path === null || depth === null) return null;
    return solids(sections(path, divisions), max(0, depth));
  },
  actions: { turn: turnGlass, pullBack: pull(-1), pullFront: pull(1) },
  display(context) {
    const { config, ports } = context, preview = !ports.path.connected;
    const given = preview ? example : ports.path.value, path = given && fits(given) ? given : null;
    const depth = instruments.sample(context, "depth");
    const drawn = path && sections(path, shown(config.divisions));
    const fault = instruments.lacking(ports, preview ? ["depth"] : ["path", "depth"]) ?? faultOf(path, drawn);
    const look = !fault && lookAt(config.view, drawn.box, max(depth, config.depth)), deep = max(0, depth);
    const ruler = look && caliper(look, drawn.box, deep), free = !ports.depth.connected;
    const glass = solidGlass({
      preview, mesh: context.output("mesh"), faces: context.output("faces"), scale: look?.scale, fault,
    }, p => {
      if (!look) return;
      const { x, y } = drawn;
      paintSolid(p, look, [{
        section: drawn, shares: [0, 1], length: deep, closed: false,
        place: (point, ring) => [x[point], y[point], (ring - 0.5) * deep], flat: point => [x[point], y[point]],
        bands: [{ plan: [], toward: look.toward, normal: ({ nx, ny }) => [nx, ny, 0] }],
        outward: end => [0, 0, end ? 1 : -1], onCap: ([x, y], end) => [x, y, (end ? 0.5 : -0.5) * deep],
        wallId: wall => wallId(drawn, wall), capId: (cap, end) => capId(drawn, cap, end),
      }]);
      if (ruler) measured(p, ruler, free);
    }, ruler && free ? ruler.ends.map((at, end) => ({ at, action: end ? "pullFront" : "pullBack" })) : []);
    return [
      glass,
      ui.column([
        instruments.scaleField(context, "depth", { width: glassWidth, min: 0, step: 10, pitch: 10 }),
        instruments.scaleField(context, "divisions", {
          label: "Curve steps", width: glassWidth, min: 1, max: 32, format: "integer", span: [1, 32],
          inactive: path && path.contours.every(contour => segments(contour).every(straight)),
        }),
      ], { gap: "joined" }),
    ];
  },
};
