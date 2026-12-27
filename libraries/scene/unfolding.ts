import type { Vector2, Vector4 } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { polyline, together } from "@gemma/graphics";
import { chain, drawings, still, type Drawing, type Layer } from "@gemma/graphics/drawing.ts";
import { at, distance, gather, plan, type Cut, type Faces } from "./attachment.ts";
import { area, beside, crop, line } from "./clipping.ts";
import type { Matrix, Path } from "@gemma/graphics/knots.ts";

type Edge = readonly [Vector2, Vector2];
interface Laid { readonly points: readonly Vector2[]; readonly box: Vector4; readonly area: number; sides?: ReturnType<typeof beside> }
interface Blank { readonly unit: number; readonly places: readonly Matrix[]; readonly under: readonly Layer[]; readonly over: readonly Layer[] }
const { max, min, round } = Math;

export const unfold = memo((faces: Faces) => {
  const { sheets, joints, cells, own, largest } = plan(faces), places: Matrix[] = [], space = 0.25 * largest;
  const lay = (face: number, place: Matrix) => own[face].map((i): Laid => {
    const points = cells[i].points.map(p => at(place, p));
    return { points, box: frame(points), area: cells[i].area };
  });
  const covers = (one: Laid, two: Laid) => {
    if ([0, 1].some(k => one.box[k] >= two.box[k + 2] || two.box[k] >= one.box[k + 2])) return false;
    two.sides ??= beside(two.points.map((a, i, all) => line(a, all[(i + 1) % all.length])).filter(side => side !== null));
    return area(crop(one.points, two.sides)) > 1e-6 * min(one.area, two.area);
  };
  let right = 0;
  sheets.forEach((_, first) => {
    if (places[first]) return;
    const part = [first], laid = lay(first, still);
    places[first] = still;
    for (const face of part) {
      const count = joints[face].length;
      for (let i = 1; i <= count; i++) {
        const joint = joints[face][i % count], back = joint && joints[joint.face][joint.edge];
        if (!joint || !back || back.face !== face || places[joint.face]) continue;
        const place = chain(places[face], back.map), next = lay(joint.face, place);
        if (next.some(one => laid.some(two => covers(one, two)))) continue;
        places[joint.face] = place;
        part.push(joint.face), laid.push(...next);
      }
    }
    const [left, bottom, end, top] = frame(part.flatMap(face => sheets[face].points.map(p => at(places[face], p))));
    const shift: Matrix = [1, 0, 0, 1, right - left, -(bottom + top) / 2];
    for (const face of part) places[face] = chain(shift, places[face]);
    right += end - left + space;
  });
  const corners = sheets.map(({ points }, face) => points.map(p => at(places[face], p)));
  const [left, bottom, end, top] = frame(corners.flat()), middle: Matrix = [1, 0, 0, 1, -(left + end) / 2, -(bottom + top) / 2];
  const settled = corners.map(points => points.map(p => at(middle, p)));

  const folds: Edge[] = [], cuts: Edge[] = [], near = 1e-6 * largest;
  settled.forEach((points, face) => points.forEach((from, i) => {
    const to = points[(i + 1) % points.length], joint = joints[face][i];
    if (distance(from, to) <= near) return;
    const other = joint && settled[joint.face], ends = other && [other[(joint.edge + 1) % other.length], other[joint.edge]];
    const together = ends && [from, to].every((p, k) => distance(p, ends[k]) <= near);
    if (!joint || !together) cuts.push([from, to]);
    else if (face < joint.face || face === joint.face && i < joint.edge) folds.push([from, to]);
  }));
  return { places: places.map(place => chain(middle, place)), corners: settled, folds, outlines: join(cuts, 10 * near), size: [end - left, top - bottom] as Vector2 };
});

function join(edges: readonly Edge[], near: number) {
  const left = edges.slice(), outlines: Vector2[][] = [];
  while (left.length) {
    const [[first, second]] = left.splice(0, 1), outline = [first];
    for (let end = second; distance(end, first) > near;) {
      const next = left.findIndex(([from]) => distance(from, end) <= near);
      if (next < 0) break;
      const [[from, to]] = left.splice(next, 1);
      outline.push(from), end = to;
    }
    outlines.push(outline);
  }
  return outlines;
}

const frame = (points: readonly Vector2[]) => points.reduce<Vector4>(([left, bottom, right, top], [x, y]) =>
  [min(left, x), min(bottom, y), max(right, x), max(top, y)], [Infinity, Infinity, -Infinity, -Infinity]);

const paper: Vector4 = [0.97, 0.953, 0.9, 1], ink: Vector4 = [0.15, 0.19, 0.21, 1];

export function rhythm([from, to]: readonly Vector2[], pen: number): Vector2 {
  const length = distance(from, to), step = length / (max(1, round((length / pen + 3) / 7)) - 3 / 7);
  return [step * 4 / 7, step * 3 / 7];
}

const blank = memo((faces: Faces) => {
  const { places, folds, outlines, size } = unfold(faces);
  let known: Blank | null = null;
  return (unit: number) => {
    if (known?.unit === unit) return known;
    const grow: Matrix = [unit, 0, 0, unit, 0, 0], pen = unit * max(...size) / 400 || 1;
    const large = (lines: readonly (readonly Vector2[])[]) => lines.map(points => points.map(p => at(grow, p)));
    const stroke = (paths: readonly Path[], width: number, dash?: Vector2): Layer => drawings.from([{ path: together(paths), stroke: { paint: ink, width, dash, cap: "Round", join: "Round" } }]).layers[0];
    const edge = large(outlines).map(points => polyline(points, true)), alike = Map.groupBy(large(folds), fold => rhythm(fold, pen)[0].toPrecision(6));
    return known = {
      unit, places: places.map(place => chain(grow, place)),
      under: [{ path: together(edge), fill: paper },
        ...Array.from(alike.values(), lines => stroke(lines.map(line => polyline(line)), pen * 2 / 3, rhythm(lines[0], pen)))],
      over: edge.length ? [stroke(edge, pen)] : [],
    };
  };
});

export function net(faces: Faces, cuts: readonly Cut[], { unit, bare }: { readonly unit: number; readonly bare: boolean }): Drawing {
  const { places, under, over } = blank(faces)(unit), art = gather(cuts, places);
  return { layers: bare ? art : [...under, ...art, ...over] };
}
