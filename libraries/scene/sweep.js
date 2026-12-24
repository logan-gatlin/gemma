import { array, choice, input, instruments, integer, number, ui } from "@gemma/core";
import { Face, Surface } from "./surface.js";
import { home } from "./viewer.js";
import { knot, path, rectangle, segments, straight } from "@gemma/graphics";
import { glassWidth, grasp, solidGlass, turnGlass } from "./solid-view.js";
import { kept, rails, sections, sweep, tracks } from "./solids.js";
import { die, dieFace, guides, lookAt, paintSweep } from "./sweep-view.js";
import { fits } from "./trace.js";

const { PI, abs, atan2, floor, hypot, log10, max, min, round } = Math;
const clamp = n => max(0, min(1, n));
const joins = { miter: "Sharp", round: "Round", bevel: "Cut" };

const bend = { contours: [{ closed: false, knots: [
  knot([-180, -80]), knot([-40, -80], [0, 0], [0, 105]), knot([100, 80], [-95, 0]), knot([180, 80]),
] }] };
const dieShape = { contours: [rectangle({ width: 54, height: 36, corner: 7 })] };
const empty = connected => !connected.includes("path") && !connected.includes("profile");
const solids = kept((profile, path, divisions, join, start, end, roll) =>
  sweep(sections(profile, divisions, true), rails(path, divisions, join, start, end), roll), 2);

function faultOf(path, profile) {
  if (!path) return "Too large";
  if (!guides(path)) return "The path has no length";
  return profile && !sections(profile, 1, true).walls.length ? "The profile is empty" : null;
}

const slide = name => ({ start, config, connected, inputs, dx, dy, shift }) => {
  const { path, profile } = empty(connected) ? { path: bend, profile: dieShape } : inputs;
  const way = path && guides(path);
  if (!way || !dx && !dy) return {};
  const { at, right, up } = lookAt(start, path, profile), spot = share => at([...way.at(share * way.length).position, 0]);
  const ends = { start: clamp(inputs.start ?? 0), end: clamp(inputs.end ?? 1) }, travel = [dx, dy].map(n => n * grasp * (shift ? 0.1 : 1));

  const spots = { start: spot(ends.start), end: spot(ends.end) };
  const both = !["start", "end"].some(key => connected.includes(key)) && hypot(spots.start[0] - spots.end[0], spots.start[1] - spots.end[1]) < 4;
  let held = name;
  if (both) {
    const [x, y] = way.at(ends.end * way.length).tangent, forward = travel[0] * (x * right[0] + y * right[1]) - travel[1] * (x * up[0] + y * up[1]);
    held = forward > 0 === ends.end - ends.start > 0.5 ? "start" : "end";
  }

  const [from, to] = held === "start" ? [0, ends.end] : [ends.start, 1], hand = spots[held].map((n, i) => n + travel[i]), count = 400;
  const points = Array.from({ length: count + 1 }, (_, i) => spot(from + (to - from) * i / count));
  const strides = points.slice(1).map(([x, y], i) => hypot(x - points[i][0], y - points[i][1])), long = strides.reduce((sum, n) => sum + n, 0);
  if (!long) return {};
  const near = strides.map((stride, i) => {
    const [ax, ay] = points[i], [bx, by] = points[i + 1];
    const t = stride && clamp(((hand[0] - ax) * (bx - ax) + (hand[1] - ay) * (by - ay)) / stride ** 2);
    return { share: from + (to - from) * (i + t) / count, off: hypot(ax + (bx - ax) * t - hand[0], ay + (by - ay) * t - hand[1]) };
  });
  const now = held === name ? clamp(config[held]) : ends[held], pace = long / (to - from), cost = ({ share, off }) => off + 0.15 * abs(share - now) * pace;
  let best = near.reduce((best, spot, i) => cost(spot) < cost(near[best]) ? i : best, 0);
  for (const way of [-1, 1]) while (near[best + way]?.off < near[best].off) best += way;
  const step = 10 ** floor(log10((shift ? 0.2 : 2) / pace)), value = max(from, min(to, Number((round(near[best].share / step) * step).toPrecision(12))));
  return both ? { ...ends, [held]: value } : { [held]: value };
};

function turnDie({ start, config, from, dx, dy, shift }) {
  const [x, y] = [from.x - 0.5, 0.5 - from.y], [a, b] = [x + dx, y - dy], step = shift ? 15 : 1;
  if (!dx && !dy || hypot(a, b) < 0.05) return {};
  const turn = atan2(b * x - a * y, a * x + b * y) * 180 / PI, roll = round((start.roll + turn) / step) * step;
  return { roll: roll + 360 * round((config.roll - roll) / 360) };
}

export default {
  name: "Sweep",
  description: "Carry a profile along a path",
  tags: ["3d", "geometry", "solid", "tube", "pipe", "ribbon", "wire", "cable", "loft", "path", "profile", "curve", "surface", "mesh", "face"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 15.8C1.8 6.4 5 2.6 12.6 2.6M7.4 15.8C7.4 11 8.8 8.6 12.6 8.6M1.8 15.8H7.4"/>
    <ellipse cx="13" cy="5.6" rx="2.4" ry="3"/>
  </svg>`,
  inputs: {
    path: path(), profile: path(),
    roll: input(number(), 0), start: input(number(), 0), end: input(number(), 1),
  },
  outputs: { mesh: Surface, faces: array(Face) },
  config: { join: "miter", divisions: 8, view: home },
  validate: {
    join: choice(...Object.keys(joins)), divisions: integer({ min: 1, max: 32 }),
    view: v => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) && abs(v[1]) <= 90,
  },
  execute({ inputs, config: { divisions, join } }) {
    const { path, profile, roll, start, end } = inputs;
    if ([path, profile, roll, start, end].includes(null)) return null;
    return solids(profile, path, divisions, join, clamp(start), clamp(end), roll);
  },
  actions: { turn: turnGlass, turnDie, pullStart: slide("start"), pullEnd: slide("end") },
  display(context) {
    const { config, ports } = context, preview = !ports.path.connected && !ports.profile.connected;
    const [path, profile] = preview ? [bend, dieShape] : ["path", "profile"].map(key => ports[key].value).map(path => path && fits(path) ? path : null);
    const [roll, start, end] = ["roll", "start", "end"].map(key => instruments.sample(context, key)), share = n => n === null ? null : clamp(n);
    const values = { path, profile, roll, start: share(start), end: share(end) };
    const fault = instruments.lacking(ports, preview ? [] : ["path"]) ?? faultOf(path, profile);
    const look = fault ? null : lookAt(config, path, profile), handles = [];
    if (look && !Object.values(values).includes(null)) for (const [key, action] of [["start", "pullStart"], ["end", "pullEnd"]]) {
      if (ports[key].connected) continue;
      const guide = guides(path), { position: [x, y], tangent: [tx, ty] } = guide.at(values[key] * guide.length);
      const at = look.at([x, y, 0]), way = look.at([x + tx, y + ty, 0]).map((n, i) => (n - at[i]) / look.scale), long = hypot(...way);
      handles.push({ at, action, way: key === "end" && long > 0.15 ? way.map(n => n / long) : null });
    }
    const curved = path => path?.contours.some(contour => !segments(contour).every(straight));
    const bent = !path || tracks(path, 1).some(({ closed, sides }) => sides.some(({ corner }, i) => corner && (i || closed)));
    return [
      solidGlass({ preview, mesh: context.output("mesh"), faces: context.output("faces"), scale: look?.scale, fault },
        p => look && paintSweep(p, look, config, values), handles),
      ui.row([
        ui.column([
          ui.ports(ui.labelValue("", !profile || preview ? "—" : profile.contours.length === 1
            ? profile.contours[0].closed ? "Closed" : "Open" : profile.contours.length + " contours"), { input: "profile" }),
          instruments.scaleField(context, "roll", { width: glassWidth - die - 7, unit: "°", step: 1, pitch: 5 }),
        ], { gap: "tight" }),
        ui.fixed(die, die, dieFace(config, profile, roll, ports.roll.connected).cursor("grab").onDrag(ui.action("turnDie"))),
      ]),
      ui.column([
        ...["start", "end"].map(key => instruments.scaleField(context, key,
          { width: glassWidth, format: "percentage", min: 0, max: 1, span: [0, 1] })),
        instruments.scaleField(context, "divisions", {
          label: "Curve steps", width: glassWidth, min: 1, max: 32, format: "integer", span: [1, 32],
          inactive: path && profile && !curved(path) && !curved(profile) && !(bent && config.join === "round"),
        }),
      ], { gap: "joined" }),
      ...bent ? [instruments.bank("join", Object.keys(joins), { label: "Corners", labels: Object.values(joins), width: glassWidth })] : [],
    ];
  },
};
