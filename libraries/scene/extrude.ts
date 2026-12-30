import type { Path } from "@gemma/graphics/knots.ts";
import { all, dense, type Numbers, type Vector2, type Vector4, type Range, type Step, type Span, type Mesh, type Kind, type Vector3 } from "@gemma/core";
import { nodeError, plugged } from "@gemma/core/internal.ts";
import { field, moved, plate, steady, travel, type Pen } from "@gemma/ui";
import { stepsOf } from "./surface.ts";
import { home } from "./orbit.ts";
import { polygon } from "@gemma/graphics";
import { paintSolid, sight, solidGlass, type Sight } from "./solid-view.ts";
import { capId, extrude, kept, sections, wallId } from "./solids.ts";
import { fits } from "./trace.ts";

interface Ruler { readonly back: Vector2; readonly front: Vector2; readonly ends: readonly [Vector2, Vector2]; beside(point: Vector2, far: number, on?: number): Vector2 }
const { ceil, hypot, log, max, min } = Math;

const example = polygon({ width: 255, height: 255, sides: 6, cornerRadius: 18 });
const solids = kept(extrude, 2);
const shown = (divisions: number | null) => min(stepsOf(divisions) ?? 16, 16);

function reachOf([, , width, height]: Vector4, depth: number) {
  const flat = 0.55 * hypot(width, height), whole = hypot(width, height, depth) / 2;
  return flat * 1.5 ** max(0, ceil(log(whole / flat) / log(1.5) - 1e-9));
}
const lookAt = (view: Vector2, [left, bottom, width, height]: Vector4, reach: number) => sight(view, [left + width / 2, bottom + height / 2, 0], reach);

function along({ right, up, scale }: Sight) {
  const across: Vector2 = [right[2], -up[2]], long = hypot(...across), way: Vector2 = [across[0] / long, across[1] / long];
  return long < 0.15 ? null : { way, unit: long * scale };
}

function caliper(look: Sight, { x, y }: { readonly x: Numbers; readonly y: Numbers }, depth: number): Ruler | null {
  const axis = along(look);
  if (!axis || !x.length) return null;
  const { at } = look, { way } = axis, out: Vector2 = way[0] > 0 ? [-way[1], way[0]] : [way[1], -way[0]];
  let far = -Infinity, edge = 0;
  for (let i = 0; i < x.length; i++) {
    const [a, b] = at([x[i], y[i], 0]), reach = a * out[0] + b * out[1];
    if (reach > far) [far, edge] = [reach, i];
  }
  const [back, front] = [-depth / 2, depth / 2].map(z => at([x[edge], y[edge], z]));
  const beside = ([x, y]: Vector2, far: number, on = 0): Vector2 => [x + out[0] * far + way[0] * on, y + out[1] * far + way[1] * on];
  return { back, front, beside, ends: [beside(back, 9, -11), beside(front, 9, 11)] };
}

function measured(p: Pen, { back, front, beside, ends }: Ruler) {
  for (const end of [back, front]) p.path([beside(end, 5), beside(end, 13)], { stroke: "#b1c4c4", width: 1 });
  p.path(ends, { stroke: "#b1c4c4", width: 1 });
}

type Row = {
  /** The outline to give a depth. */
  path: Path | null;
  /** How thick it gets. */
  depth: Range<0> & Step<10> | null;
  /** How many pieces each curve is cut into; more look smoother. */
  curveSteps: Range<1, 32> & Step<1> & Span<1, 32> | null;
};

type Result = {
  /** The finished mesh. */
  mesh: Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3>; uv: Kind<Vector2>; face: Kind<number> }> | null;
};

export default class Extrude {
  static meta = {
    name: "Extrude",
    description: "Give a filled path a depth",
    tags: ["3d", "geometry", "solid", "path", "depth", "outline", "shape", "thickness", "prism", "hole", "surface", "mesh", "face", "cylinder", "3d text"],
    accent: "#8fd0ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M1.8 7.2H10V15.6H1.8ZM1.8 7.2 6.6 2.4H15.6V10.8L10 15.6M10 7.2 15.6 2.4"/>
    </svg>`,
  };
  view = home;
  depth: Range<0> & Step<10> = 100;
  curveSteps: Range<1, 32> & Step<1> & Span<1, 32> = 16;

  execute(rows: readonly Row[]): Result[] {
    return rows.map(({ path: given, depth, curveSteps }) => {
      const path = dense(given);
      if (!path || depth === null || curveSteps === null) return { mesh: null };
      const { contours } = path;
      if (contours.length && !contours.some(contour => contour.closed)) throw "The path is open";
      return { mesh: solids(sections(path, stepsOf(curveSteps)), depth) };
    });
  }

  display({ path: given, depth, curveSteps }: Row) {
    const { outputs, index } = all<Extrude>(), mesh = outputs[index]?.mesh;
    const preview = !plugged("path"), shape = nodeError() ? null : dense(given), path = preview ? example : shape && fits(shape) ? shape : null;
    const deep = depth ?? 0, drawn = path && sections(path, shown(curveSteps)), box = drawn && depth !== null ? drawn.box : null;
    const note = !path || depth === null ? "—" : box ? null : "The area is 0";
    const need = box && reachOf(box, deep), look = need && box ? lookAt(this.view, box, travel("reach", steady(need, old => old >= need))) : null;
    const ruler = look && box && drawn && caliper(look, drawn, deep), axis = look && along(look);
    const glass = solidGlass(this, { preview, mesh, scale: look?.scale, note }, p => {
      if (!look || !drawn) return;
      const { x, y } = drawn;
      paintSolid(p, look, [{
        section: drawn, shares: [0, 1], length: deep, closed: false,
        place: (point, ring) => [x[point], y[point], (ring - 0.5) * deep], flat: point => [x[point], y[point]],
        bands: [{ plan: [], toward: look.toward, normal: ({ nx, ny }) => [nx, ny, 0] }],
        outward: end => [0, 0, end ? 1 : -1], onCap: ([x, y], end) => [x, y, (end ? 0.5 : -0.5) * deep],
        wallId: wall => wallId(drawn, wall), capId: (cap, end) => capId(drawn, cap, end),
      }]);
    }, ruler && axis ? ruler.ends.map((at, end) => ({ at, way: axis.way.map(n => end ? n : -n) as unknown as Vector2, onDrag: plugged("depth") ? { depth } : ({ dx, dy }) => ({ depth:
      moved(deep, (end ? 1 : -1) * (dx * axis.way[0] + dy * axis.way[1]), 2 / axis.unit, { min: 0 }) }) })) : [], p => { if (ruler) measured(p, ruler); });
    return plate(glass, field("depth"), field("curveSteps"));
  }
}
