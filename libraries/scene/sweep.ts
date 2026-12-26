import { type Gappy, choice, input, instruments, node, number, output, ui, type Hand, type Vector2, setting } from "@gemma/core";
import { dense, clamp, filled, plural, vectors } from "@gemma/core/internal.ts";
import { stepsOf, Surface } from "./surface.ts";
import { lookAround, viewSetting } from "./orbit.ts";
import { knot, path, rectangle } from "@gemma/graphics";
import { joins } from "@gemma/graphics/drawing.ts";
import { solidGlass, type Handle } from "./solid-view.ts";
import { kept, rails, sections, sweep } from "./solids.ts";
import { die, dieFace, guides, lookAt, paintSweep } from "./sweep-view.ts";
import { fits } from "./trace.ts";
import type { Path } from "@gemma/graphics/knots.ts";

type Way = "start" | "end";
interface Setting { readonly path: Gappy<Path> | null; readonly profile: Gappy<Path> | null; readonly start: number | null; readonly end: number | null; readonly curveSteps: number | null; readonly join: string; readonly view: Vector2 }
interface Slide extends Pick<Hand, "dx" | "dy" | "settled"> { readonly start: Setting; readonly config: Readonly<Record<Way, number>>; readonly connected: readonly string[] }
interface Turn extends Pick<Hand, "dx" | "dy" | "from" | "turned"> { readonly start: { readonly rotation: number | null }; readonly config: { readonly rotation: number } }
const { PI, abs, atan2, hypot, max, min } = Math;

const bend: Path = { contours: [{ closed: false, knots: [
  knot([-180, -80]), knot([-40, -80], [0, 0], [0, 105]), knot([100, 80], [-95, 0]), knot([180, 80]),
] }] };
const dieShape = rectangle({ width: 54, height: 36, cornerRadius: 7 });
const empty = (connected: readonly string[]) => !connected.includes("path") && !connected.includes("profile");
const solids = kept((profile: Path, path: Path, divisions: number, join: string, start: number, end: number, rotation: number) =>
  sweep(sections(profile, divisions, true), rails(path, divisions, join, start, end), rotation), 2);

const along = (way: NonNullable<ReturnType<typeof guides>>, share: number): { readonly position: Vector2; readonly tangent: Vector2 } => way.at(share * way.length) ?? { position: [0, 0], tangent: [1, 0] };
const slide = (name: Way) => ({ start, config, connected, dx, dy, settled }: Slide) => {
  const { path, profile } = empty(connected) ? { path: bend, profile: dieShape } : { path: dense(start.path), profile: dense(start.profile) };
  const way = path && guides(path);
  if (!way || !dx && !dy) return {};
  const { at, right, up } = lookAt(start, path, profile), spot = (share: number) => at([...along(way, share).position, 0]);
  const ends = { start: start.start ?? 0, end: start.end ?? 1 };
  const spots = { start: spot(ends.start), end: spot(ends.end) };
  let held = name;
  if (!["start", "end"].some(key => connected.includes(key)) && hypot(spots.start[0] - spots.end[0], spots.start[1] - spots.end[1]) < 4) {
    const [x, y] = along(way, ends.end).tangent, forward = dx * (x * right[0] + y * right[1]) - dy * (x * up[0] + y * up[1]);
    held = forward > 0 === ends.end - ends.start > 0.5 ? "start" : "end";
  }

  const [from, to] = held === "start" ? [0, ends.end] : [ends.start, 1], hand = vectors.plus(spots[held], [dx, dy]), count = 400;
  const points = Array.from({ length: count + 1 }, (_, i) => spot(from + (to - from) * i / count));
  const strides = points.slice(1).map(([x, y], i) => hypot(x - points[i][0], y - points[i][1])), long = strides.reduce((sum, n) => sum + n, 0);
  if (!long) return {};
  const near = strides.map((stride, i) => {
    const [ax, ay] = points[i], [bx, by] = points[i + 1];
    const t = stride && clamp(((hand[0] - ax) * (bx - ax) + (hand[1] - ay) * (by - ay)) / stride ** 2);
    return { share: from + (to - from) * (i + t) / count, off: hypot(ax + (bx - ax) * t - hand[0], ay + (by - ay) * t - hand[1]) };
  });
  const now = held === name ? config[held] : ends[held], pace = long / (to - from), cost = ({ share, off }: typeof near[number]) => off + 0.15 * abs(share - now) * pace;
  let best = near.reduce((best, spot, i) => cost(spot) < cost(near[best]) ? i : best, 0);
  for (const way of [-1, 1]) while ((near[best + way]?.off ?? Infinity) < near[best].off) best += way;
  const value = max(from, min(to, settled(near[best].share, 1 / pace)));
  return held === "start" ? { start: value } : { end: value };
};

function turnDie({ start, config, from, dx, dy, turned }: Turn) {
  const [x, y] = [from.x - die / 2, die / 2 - from.y], [a, b] = [x + dx, y - dy];
  if (!dx && !dy || hypot(a, b) < 3) return {};
  return { rotation: turned((start.rotation ?? 0) + atan2(b * x - a * y, a * x + b * y) * 180 / PI, config.rotation) };
}

export default node({
  name: "Sweep",
  description: "Carry a profile along a path",
  tags: ["3d", "geometry", "solid", "tube", "pipe", "ribbon", "wire", "cable", "loft", "path", "profile", "curve", "surface", "mesh", "face", "torus", "donut", "bowl", "vase", "lathe", "revolve"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 15.8C1.8 6.4 5 2.6 12.6 2.6M7.4 15.8C7.4 11 8.8 8.6 12.6 8.6M1.8 15.8H7.4"/>
    <ellipse cx="13" cy="5.6" rx="2.4" ry="3"/>
  </svg>`,
  settings: { join: setting(choice(...joins), "Sharp"), view: viewSetting },
  inputs: {
    path: input(path(), null, "The way to go along."),
    profile: input(path(), null, "The outline that is carried along."),
    rotation: input(number({ unit: "°" }), 0, "How far the outline is turned, in degrees."),
    start: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 0, "Where on the path the mesh begins, from 0 to 1."),
    end: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 1, "Where on the path the mesh ends, from 0 to 1."),
    curveSteps: input(number({ min: 1, max: 32, step: 1, span: [1, 32] }), 16, "How many pieces each curve is cut into; more look smoother."),
  },
  outputs: { mesh: output(Surface, "The finished mesh.") },
  execute({ path, profile, rotation, start, end, curveSteps, join }) {
    if (!path || !profile || rotation === null || start === null || end === null || curveSteps === null) return null;
    return { mesh: solids(dense(profile), dense(path), stepsOf(curveSteps), join, start, end, rotation) };
  },
  actions: { look: lookAround, turnDie, pullStart: slide("start"), pullEnd: slide("end") },
  display(context) {
    const { ports } = context, preview = !ports.path.connected && !ports.profile.connected;
    const config = { ...context.config, curveSteps: instruments.sample(context, "curveSteps") };
    const able = (path: Path | null) => path && fits(path) ? path : null, path = preview ? bend : able(ports.path.value), profile = preview ? dieShape : able(ports.profile.value);
    const { rotation, start, end } = instruments.samples(context, ["rotation", "start", "end"]), values = { path, profile, rotation, start, end };
    const guide = path && guides(path), note = !path ? "—" : !guide ? "The path has no length" : profile && !sections(profile, 1, true).walls.length ? "The profile is empty" : null;
    const look = note || !path ? null : lookAt(config, path, profile), handles: Handle[] = [];
    if (look && guide && filled(values)) for (const [key, action] of [["start", "pullStart"], ["end", "pullEnd"]] as const) {
      const { position: [x, y], tangent: [tx, ty] } = along(guide, values[key]);
      const at = look.at([x, y, 0]), way = vectors.minus(look.at([x + tx, y + ty, 0]), at);
      handles.push({ at, action: !ports[key].connected && action, way: key === "end" && hypot(...way) > 0.15 * look.scale ? vectors.unit(way) : null });
    }
    return [
      solidGlass({ preview, mesh: context.outputs.mesh, scale: look?.scale, note },
        p => { if (look && path) paintSweep(p, look, config, { ...values, path }); }, handles),
      ui.row([
        ui.column([
          ui.ports(ui.readout(!profile || preview ? null : profile.contours.length === 1
            ? profile.contours[0].closed ? "Closed" : "Open" : plural(profile.contours.length, "contour")), { input: "profile" }),
          ui.number("rotation", { step: 1 }),
        ], { gap: "tight" }),
        ui.fixed(die, die, dieFace(config, profile, rotation, ports.rotation.connected).onDrag(!ports.rotation.connected && ui.action("turnDie"))),
      ]),
      ...(["start", "end"] as const).map(key => ui.number(key)),
      ui.number("curveSteps"),
      ui.select("join", { label: "Corners" }),
    ];
  },
});
