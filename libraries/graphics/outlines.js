import { corners } from "./knots.js";

const { PI, abs, atan2, cos, hypot, max, min, sin, tan } = Math;
const arm = angle => 4 / 3 * tan(angle / 4);
const alone = contour => ({ contours: [contour] });

export const together = paths => ({ contours: paths.flatMap(path => path.contours) });
export const polyline = (points, closed) => alone(corners(points, closed));

function rounded(points, radius = 0) {
  if (!(radius > 0)) return corners(points, true);
  const n = points.length, knots = [];
  points.forEach(([x, y], i) => {
    const toward = ([px, py]) => {
      const dx = px - x, dy = py - y, length = hypot(dx, dy);
      return { length, x: length ? dx / length : 0, y: length ? dy / length : 0 };
    };
    const back = toward(points[(i + n - 1) % n]), on = toward(points[(i + 1) % n]);
    const turn = abs(atan2(back.y * on.x - back.x * on.y, -back.x * on.x - back.y * on.y));
    const cut = min(radius * tan(turn / 2), back.length / 2, on.length / 2);
    if (!(cut > 0) || turn > PI - 1e-6) return knots.push([x, y, 0, 0, 0, 0]);
    const reach = cut - arm(turn) * cut / tan(turn / 2);
    const start = [x + back.x * cut, y + back.y * cut], end = [x + on.x * cut, y + on.y * cut];
    knots.push([...start, 0, 0, x + back.x * reach - start[0], y + back.y * reach - start[1]]);
    knots.push([...end, x + on.x * reach - end[0], y + on.y * reach - end[1], 0, 0]);
  });
  const near = (a, b) => hypot(a[0] - b[0], a[1] - b[1]) < 1e-9 * (abs(a[0]) + abs(a[1]) + radius);
  const kept = [];
  for (const knot of knots) {
    const last = kept.at(-1);
    if (last && near(last, knot)) kept[kept.length - 1] = [...last.slice(0, 4), ...knot.slice(4)];
    else kept.push(knot);
  }
  if (kept.length > 1 && near(kept[0], kept.at(-1))) kept[0] = [...kept[0].slice(0, 2), ...kept.pop().slice(2, 4), ...kept[0].slice(4)];
  return { closed: true, knots: kept };
}

export const line = ({ position: [x, y] = [0, 0], width, height }) =>
  polyline([[x - width / 2, y - height / 2], [x + width / 2, y + height / 2]]);

export function rectangle({ position: [x, y] = [0, 0], width, height, cornerRadius = 0 }) {
  const w = abs(width) / 2, h = abs(height) / 2;
  return alone(rounded([[x + w, y + h], [x - w, y + h], [x - w, y - h], [x + w, y - h]], cornerRadius));
}

export function ellipse({ position: [x, y] = [0, 0], width, height }) {
  const w = abs(width) / 2, h = abs(height) / 2, a = w * arm(PI / 2), b = h * arm(PI / 2);
  return alone({
    closed: true,
    knots: [[x + w, y, 0, -b, 0, b], [x, y + h, a, 0, -a, 0], [x - w, y, 0, b, 0, -b], [x, y - h, -a, 0, a, 0]],
  });
}

export const maxSides = 1000;
export function polygon({ position: [x, y] = [0, 0], width, height, sides, cornerRadius = 0 }) {
  const w = abs(width) / 2, h = abs(height) / 2, n = max(3, min(maxSides, Math.round(sides)));
  return alone(rounded(Array.from({ length: n }, (_, i) => {
    const angle = PI / 2 + 2 * PI * i / n;
    return [x + w * cos(angle), y + h * sin(angle)];
  }), cornerRadius));
}

export function through(points, closed = false, handles = []) {
  const n = points.length, none = [0, 0];
  const at = i => closed ? points[(i + n) % n] : points[i];
  const toward = (a, b) => {
    const dx = b[0] - a[0], dy = b[1] - a[1], length = hypot(dx, dy);
    return length ? [dx / length, dy / length, length] : null;
  };
  const reach = ([x, y], side) => {
    const length = 2 * side[2] / (3 * (1 + max(0, x * side[0] + y * side[1])));
    return [x * length, y * length];
  };
  const back = ([x, y]) => [-x, -y];
  const knots = points.map((point, i) => {
    const [into, out] = handles[i] ?? [null, null];
    const before = at(i - 1) && toward(at(i - 1), point), after = at(i + 1) && toward(point, at(i + 1));
    const turn = before && after && toward(none, [before[0] + after[0], before[1] + after[1]]);
    return [...point, into ?? (turn ? back(reach(turn, before)) : none), out ?? (turn ? reach(turn, after) : none)];
  });
  const end = (i, next, own, far) => {
    if (closed || n < 2 || handles[i]?.[own - 2]) return;
    const side = toward(points[i], points[next]), turn = toward(none, back(knots[next][far]));
    if (!side || !turn) return;
    const along = turn[0] * side[0] + turn[1] * side[1];
    const mirrored = [2 * along * side[0] - turn[0], 2 * along * side[1] - turn[1]];
    knots[i][own] = reach(mirrored, side);
  };
  end(0, 1, 3, 2);
  end(n - 1, n - 2, 2, 3);
  return alone({ closed, knots: knots.map(([x, y, into, out]) => [x, y, ...into, ...out]) });
}
