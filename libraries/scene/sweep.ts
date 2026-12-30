import { all, dense, type Pull, type Handler, type Vector2, type Range, type Span, type Step, type Mesh, type Kind, type Vector3, type Degrees, type Percent } from "@gemma/core";
import { clamp, filled, nodeError, vectors, plugged } from "@gemma/core/internal.ts";
import { field, moved, plate, row } from "@gemma/ui";
import { stepsOf } from "./surface.ts";
import { home } from "./orbit.ts";
import { knot, rectangle } from "@gemma/graphics";
import { solidGlass, type Handle } from "./solid-view.ts";
import { kept, rails, sections, sweep } from "./solids.ts";
import { dieFace, guides, lookAt, paintSweep } from "./sweep-view.ts";
import { fits } from "./trace.ts";
import type { Path } from "@gemma/graphics/knots.ts";

type Way = "start" | "end";
const { abs, hypot } = Math;

const bend: Path = { contours: [{ closed: false, knots: [
  knot([-180, -80]), knot([-40, -80], [0, 0], [0, 105]), knot([100, 80], [-95, 0]), knot([180, 80]),
] }] };
const dieShape = rectangle({ width: 54, height: 36, cornerRadius: 7 });
const solids = kept((profile: Path, path: Path, divisions: number, join: string, start: number, end: number, rotation: number) =>
  sweep(sections(profile, divisions, true), rails(path, divisions, join, start, end), rotation), 2);

const along = (way: NonNullable<ReturnType<typeof guides>>, share: number): { readonly position: Vector2; readonly tangent: Vector2 } => way.at(share * way.length) ?? { position: [0, 0], tangent: [1, 0] };
function handles(way: NonNullable<ReturnType<typeof guides>>, { at, right, up }: ReturnType<typeof lookAt>, ends: Record<Way, number>): Handle[] {
  const spot = (share: number) => at([...along(way, share).position, 0]);
  const spots = { start: spot(ends.start), end: spot(ends.end) }, { tangent: [x, y] } = along(way, ends.end);
  const tangent: Vector2 = [x * right[0] + y * right[1], -x * up[0] - y * up[1]];
  const arrow = hypot(...tangent) > 0.15 ? vectors.unit(tangent) : null;
  const pull = (key: Way) => {
    const [from, to] = key === "start" ? [0, ends.end] : [ends.start, 1], count = 400;
    let now = ends[key];
    return ({ dx, dy }: Pull) => {
      if (!dx && !dy) return ends[key];
      const hand = vectors.plus(spots[key], [dx, dy]);
      const points = Array.from({ length: count + 1 }, (_, i) => spot(from + (to - from) * i / count));
      const strides = points.slice(1).map(([x, y], i) => hypot(x - points[i][0], y - points[i][1])), long = strides.reduce((sum, n) => sum + n, 0);
      if (!long) return;
      const near = strides.map((stride, i) => {
        const [ax, ay] = points[i], [bx, by] = points[i + 1];
        const t = stride && clamp(((hand[0] - ax) * (bx - ax) + (hand[1] - ay) * (by - ay)) / stride ** 2);
        return { share: from + (to - from) * (i + t) / count, off: hypot(ax + (bx - ax) * t - hand[0], ay + (by - ay) * t - hand[1]) };
      });
      const pace = long / (to - from), cost = ({ share, off }: typeof near[number]) => off + 0.15 * abs(share - now) * pace;
      let best = near.reduce((best, spot, i) => cost(spot) < cost(near[best]) ? i : best, 0);
      for (const way of [-1, 1]) while ((near[best + way]?.off ?? Infinity) < near[best].off) best += way;
      now = moved(from, (near[best].share - from) * pace, 1 / pace, { min: from, max: to });
      return now;
    };
  };
  const start = pull("start"), end = pull("end");
  const first: Handle = { at: spots.start, onDrag: plugged("start") ? { start: ends.start } : p => ({ start: start(p) }) };
  const last: Handle = { at: spots.end, way: arrow, onDrag: plugged("end") ? { end: ends.end } : p => ({ end: end(p) }) };
  if (hypot(...vectors.minus(spots.start, spots.end)) >= 16) return [first, last];
  if (plugged("end")) return [first];
  if (plugged("start")) return [last];
  const onDrag: Handler = p => {
    if (!p.dx && !p.dy) return ends;
    return vectors.dot([p.dx, p.dy], tangent) > 0 === ends.end - ends.start > 0.5 ? { start: start(p) } : { end: end(p) };
  };
  return [{ at: spots.end, onDrag }];
}

type Row = {
  /** The way to go along. */
  path: Path | null;
  /** The outline that is carried along. */
  profile: Path | null;
  /** How far the outline is turned, in degrees. */
  rotation: Degrees | null;
  /** Where on the path the mesh begins, from 0 to 1. */
  start: Percent & Span<0, 1> | null;
  /** Where on the path the mesh ends, from 0 to 1. */
  end: Percent & Span<0, 1> | null;
  /** How many pieces each curve is cut into; more look smoother. */
  curveSteps: Range<1, 32> & Step<1> & Span<1, 32> | null;
};

type Result = {
  /** The finished mesh. */
  mesh: Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3>; uv: Kind<Vector2>; face: Kind<number> }> | null;
};

export default class Sweep {
  static meta = {
    name: "Sweep",
    description: "Carry a profile along a path",
    tags: ["3d", "geometry", "solid", "tube", "pipe", "ribbon", "wire", "cable", "loft", "path", "profile", "curve", "surface", "mesh", "face", "torus", "donut", "bowl", "vase", "lathe", "revolve"],
    accent: "#8fd0ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M1.8 15.8C1.8 6.4 5 2.6 12.6 2.6M7.4 15.8C7.4 11 8.8 8.6 12.6 8.6M1.8 15.8H7.4"/>
      <ellipse cx="13" cy="5.6" rx="2.4" ry="3"/>
    </svg>`,
  };
  view = home;
  join: "Sharp" | "Round" | "Cut" = "Sharp";
  rotation: Degrees = 0;
  start: Percent & Span<0, 1> = 0;
  end: Percent & Span<0, 1> = 1;
  curveSteps: Range<1, 32> & Step<1> & Span<1, 32> = 16;

  execute(given: readonly Row[]): Result[] {
    const { join } = this;
    return given.map(({ path, profile, rotation, start, end, curveSteps }) => {
      if (!path || !profile || rotation === null || start === null || end === null || curveSteps === null) return { mesh: null };
      return { mesh: solids(dense(profile), dense(path), stepsOf(curveSteps), join, start, end, rotation) };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Sweep>(), mesh = outputs[index]?.mesh;
    const config = { view: this.view, join: this.join, curveSteps: given.curveSteps };
    const preview = !plugged("path") && !plugged("profile"), error = nodeError();
    const able = (path: Path | null) => path && fits(path) ? path : null, path = preview ? bend : error ? null : able(dense(given.path)), profile = preview ? dieShape : error ? null : able(dense(given.profile));
    const { rotation, start, end } = given, values = { path, profile, rotation, start, end };
    const guide = path && guides(path), note = !path ? "—" : !guide ? "The path has no length" : profile && !sections(profile, 1, true).walls.length ? "The profile is empty" : null;
    const look = note || !path ? null : lookAt(config, path, profile);
    return plate(
      solidGlass(this, { preview, mesh, scale: look?.scale, note },
        draw => { if (look && path) paintSweep(draw, look, config, { ...values, path }); },
        look && guide && filled(values) ? handles(guide, look, values) : []).ports({ input: "profile", at: 0.73 }),
      row(field("rotation", { step: 1 }).width(238).height(50).fontSize(20), dieFace(config, profile, rotation)),
      field("start"), field("end"), field("curveSteps"), field("join", { label: "Corners" }),
    );
  }
}
