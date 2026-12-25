import { memo } from "@gemma/core";
import { polyline, together } from "@gemma/graphics";
import { chain, still } from "@gemma/graphics/drawing.js";
import { at, distance, gather, plan } from "./attachment.js";
import { area, beside, crop, line } from "./clipping.js";

const { max, min, round } = Math;

export const unfold = memo(faces => {
  const { sheets, joints, cells, own, largest } = plan(faces), places = [], space = 0.25 * largest;
  const lay = (face, place) => own[face].map(i => {
    const points = cells[i].points.map(p => at(place, p));
    return { points, box: frame(points), area: cells[i].area };
  });
  const covers = (one, two) => {
    if ([0, 1].some(k => one.box[k] >= two.box[k + 2] || two.box[k] >= one.box[k + 2])) return false;
    two.sides ??= beside(two.points.map((a, i, all) => line(a, all[(i + 1) % all.length])).filter(Boolean));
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
        if (!back || back.face !== face || places[joint.face]) continue;
        const place = chain(places[face], back.map), next = lay(joint.face, place);
        if (next.some(one => laid.some(two => covers(one, two)))) continue;
        places[joint.face] = place;
        part.push(joint.face), laid.push(...next);
      }
    }
    const [left, bottom, end, top] = frame(part.flatMap(face => sheets[face].points.map(p => at(places[face], p))));
    const shift = [1, 0, 0, 1, right - left, -(bottom + top) / 2];
    for (const face of part) places[face] = chain(shift, places[face]);
    right += end - left + space;
  });
  const corners = sheets.map(({ points }, face) => points.map(p => at(places[face], p)));
  const [left, bottom, end, top] = frame(corners.flat()), middle = [1, 0, 0, 1, -(left + end) / 2, -(bottom + top) / 2];
  const settled = corners.map(points => points.map(p => at(middle, p)));

  const folds = [], cuts = [], near = 1e-6 * largest;
  settled.forEach((points, face) => points.forEach((from, i) => {
    const to = points[(i + 1) % points.length], joint = joints[face][i];
    if (distance(from, to) <= near) return;
    const other = joint && settled[joint.face], ends = other && [other[(joint.edge + 1) % other.length], other[joint.edge]];
    const together = ends && [from, to].every((p, k) => distance(p, ends[k]) <= near);
    if (!together) cuts.push([from, to]);
    else if (face < joint.face || face === joint.face && i < joint.edge) folds.push([from, to]);
  }));
  return { places: places.map(place => chain(middle, place)), corners: settled, folds, outlines: join(cuts, 10 * near), size: [end - left, top - bottom] };
});

function join(edges, near) {
  const left = edges.slice(), outlines = [];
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

const frame = points => points.reduce(([left, bottom, right, top], [x, y]) =>
  [min(left, x), min(bottom, y), max(right, x), max(top, y)], [Infinity, Infinity, -Infinity, -Infinity]);

const paper = [0.97, 0.953, 0.9, 1], ink = [0.15, 0.19, 0.21, 1];

export function rhythm([from, to], pen) {
  const length = distance(from, to), step = length / (max(1, round((length / pen + 3) / 7)) - 3 / 7);
  return [step * 4 / 7, step * 3 / 7];
}

const blank = memo(faces => {
  const { places, folds, outlines, size } = unfold(faces), known = {};
  return unit => {
    if (known.unit === unit) return known;
    const grow = [unit, 0, 0, unit, 0, 0], pen = unit * max(...size) / 400 || 1;
    const large = lines => lines.map(points => points.map(p => at(grow, p)));
    const stroke = (paths, width, dash) => ({ path: together(paths), stroke: { paint: ink, width, ...(dash && { dash }), cap: "Round", join: "Round" } });
    const edge = large(outlines).map(points => polyline(points, true)), alike = Map.groupBy(large(folds), fold => rhythm(fold, pen)[0].toPrecision(6));
    return Object.assign(known, {
      unit, places: places.map(place => chain(grow, place)),
      under: [{ path: together(edge), fill: paper },
        ...Array.from(alike.values(), lines => stroke(lines.map(line => polyline(line)), pen * 2 / 3, rhythm(lines[0], pen)))],
      over: edge.length ? [stroke(edge, pen)] : [],
    });
  };
});

export function net(faces, cuts, { unit, bare }) {
  const { places, under, over } = blank(faces)(unit), art = gather(cuts, places);
  return { layers: bare ? art : [...under, ...art, ...over] };
}
