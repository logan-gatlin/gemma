import type { Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { applied, flipped, three, type Rows } from "@gemma/graphics/matrices.ts";
import { cameras, lensFault, project, viewOf, type Camera } from "./view.ts";

export interface Match { readonly point: Vector3; readonly pixel: Vector2 }
interface Pose { readonly axes: Rows; readonly offset: Vector3; readonly focal: number; readonly center: Vector2 }
interface Fit { readonly camera: Camera | null; readonly fault: string | null; readonly excluded?: number }
const { abs, hypot, max, min } = Math, { cross, dot, minus, plus, times, unit } = vectors;

function factor(rows: number[][], damping = 0) {
  const n = rows[0].length - 1;
  const upper = Array.from({ length: n }, (_, i) => {
    const row = new Float64Array(n + 1);
    row[i] = damping;
    return row;
  });
  for (const original of rows) {
    const row = original.slice();
    for (let i = 0; i < n; i++) {
      if (!row[i]) continue;
      const top = upper[i], length = hypot(top[i], row[i]), c = top[i] / length, s = row[i] / length;
      top[i] = length;
      for (let k = i + 1; k <= n; k++) {
        const a = top[k], b = row[k];
        top[k] = c * a + s * b;
        row[k] = c * b - s * a;
      }
    }
  }
  return upper;
}

function back(upper: Float64Array[], column?: number) {
  const n = upper.length, answer = Array<number>(n);
  for (let i = n - 1; i >= 0; i--) {
    const row = upper[i];
    if (!(row[i] > 1e-8)) return null;
    let value = column == null ? row[n] : Number(i === column);
    for (let k = i + 1; k < n; k++) value -= row[k] * answer[k];
    answer[i] = value / row[i];
  }
  return answer;
}

const solve = (rows: number[][], damping = 0) => back(factor(rows, damping));

function basis(across: Vector3, forward: Vector3): Rows | null {
  const down = unit(cross(forward, across));
  return down && [cross(down, forward), down, forward];
}

const mirror = "These points make a mirror image", behind = "Some points are behind the projector";
const uncertain = "Spread the points in depth to fix the lens";
const disagree = "The marks disagree. Check the pairs";

function linear(matches: readonly Match[]): Pose | string | null {
  const coefficients = solve(matches.flatMap(({ point, pixel: [u, v] }) => [
    [...point, 1, 0, 0, 0, 0, ...times(point, -u), u],
    [0, 0, 0, 0, ...point, 1, ...times(point, -v), v],
  ]));
  if (!coefficients) return null;
  const [a, b, c] = three(i => three(k => coefficients[4 * i + k])), forward = unit(c);
  if (!forward) return null;
  const axes = basis(a, forward);
  if (!axes) return null;
  if (matches.some(({ point }) => 1 + dot(c, point) <= 0)) return behind;
  if (dot(b, axes[1]) <= 0) return mirror;
  const depth = 1 / hypot(...c), focal = (dot(a, axes[0]) + dot(b, axes[1])) * depth / 2;
  const cx = dot(a, forward) * depth, cy = dot(b, forward) * depth;
  return { axes, offset: [(coefficients[3] - cx) * depth / focal, (coefficients[7] - cy) * depth / focal, depth], focal, center: [cx, cy] };
}

function affine(matches: readonly Match[]): Pose | null {
  const row = (i: number) => solve(matches.map(({ point, pixel }) => [...point, 1, pixel[i]]));
  const u = row(0), v = row(1);
  if (!u || !v) return null;
  const a = three(k => u[k]), b = three(k => v[k]), forward = unit(cross(a, b));
  const axes = forward && basis(a, forward);
  const scale = (hypot(...a) + hypot(...b)) / 2, focal = 1.4;
  return axes && { axes, offset: [u[3] / scale, v[3] / scale, focal / scale], focal, center: [0, 0] };
}

function equations(matches: readonly Match[], { axes, offset, focal, center }: Pose) {
  const rows: number[][] = [];
  let loss = 0;
  for (const { point, pixel } of matches) {
    const local = applied(axes, point), [x, y, z] = plus(local, offset);
    if (!(z > 0)) return null;
    const scale = focal / z;
    for (const i of [0, 1]) {
      const size = (i ? y : x) * scale, error = pixel[i] - center[i] - size;
      const gradient: Vector3 = [i ? 0 : scale, i ? scale : 0, -size / z];
      rows.push([...cross(local, gradient), ...gradient, size, 1 - i, i, error]);
      loss += error * error;
    }
  }
  return { rows, loss };
}

function refine(matches: readonly Match[], start: Pose) {
  let pose = start, fit = equations(matches, pose), damping = 0.001;
  if (!fit) return null;
  for (let i = 0; i < 24 && fit.loss > 1e-24; i++) {
    const step = solve(fit.rows, damping);
    if (!step) break;
    const rotation = three(k => step[k]), world = flipped(pose.axes);
    const turn = (v: Vector3) => applied(world, plus(v, cross(v, rotation)));
    const forward = unit(turn([0, 0, 1]));
    const axes = forward && basis(turn([1, 0, 0]), forward);
    if (!axes) return null;
    const next: Pose = {
      axes, offset: plus(pose.offset, step.slice(3, 6)), focal: pose.focal * Math.exp(step[6]), center: plus(pose.center, step.slice(7)),
    };
    const trial = equations(matches, next);
    if (trial && trial.loss < fit.loss) {
      const better = fit.loss - trial.loss;
      pose = next;
      fit = trial;
      if (better < 1e-16) break;
      damping = max(1e-7, damping / 3);
    } else damping *= 5;
  }
  return { ...pose, ...fit };
}

function stable({ rows, loss, offset }: NonNullable<ReturnType<typeof refine>>, frame: Vector2) {
  const [w, h] = frame, upper = factor(rows), variance = loss / (rows.length - upper.length);
  const noise = Math.sqrt(variance) * h < 1e-4 ? 1e-6 / h : max(0.25 / h, Math.sqrt(variance));
  const movement = 0.15 * hypot(...offset);
  const limits = [0.1, 0.1, 0.1, movement, movement, movement, 0.15, 0.1 * w / h, 0.1];
  const uncertainty = limits.map(() => 0);
  for (let i = 0; i < upper.length; i++) {
    const column = back(upper, i);
    if (!column) return false;
    column.forEach((value, k) => uncertainty[k] += (value * noise) ** 2);
  }
  return uncertainty.every((v, k) => v < limits[k] ** 2);
}

function thickness(points: readonly Vector3[]) {
  const longest = (a: Vector3, b: Vector3) => dot(a, a) > dot(b, b) ? a : b;
  const line = points.reduce(longest), area = points.map(point => cross(line, point)).reduce(longest), normal = unit(area);
  if (!normal) return 0;
  const width = hypot(...area) / hypot(...line);
  return points.reduce((d, point) => max(d, abs(dot(normal, point))), 0) / width;
}

function estimate(matches: readonly Match[], frame: Vector2) {
  const n = matches.length, [w, h] = frame;
  const mean = matches.reduce<Vector3>((sum, { point }) => plus(sum, point, 1 / n), [0, 0, 0]);
  const radius = matches.reduce((r, { point }) => max(r, hypot(...minus(point, mean))), 0);
  const normalized = matches.map(({ point, pixel: [x, y] }) => ({ point: times(minus(point, mean), 1 / (radius || 1)), pixel: [(x - w / 2) / h, (y - h / 2) / h] as const }));
  const depth = thickness(normalized.map(({ point }) => point));
  if (depth < 0.003) return "Pick a point farther from this plane";
  const initial = linear(normalized);
  if (typeof initial === "string") return initial;
  let pose = initial && refine(normalized, initial);
  if (!pose || pose.loss * h * h > n) {
    const guess = affine(normalized), other = guess && refine(normalized, guess);
    if (!pose || other && other.loss < pose.loss) pose = other;
  }
  if (!pose) return uncertain;
  const { axes, offset, focal, center: [x, y], loss, rows } = pose;
  const rms = h * Math.sqrt(loss / n);
  if (depth < 0.01 && rms > 1e-4) return "Pick a point farther from this plane";
  for (let i = 0; i < rows.length; i += 2) {
    if (hypot(rows[i][9], rows[i + 1][9]) * h > 2) return disagree;
  }
  if (!stable(pose, frame)) return uncertain;
  const angle = Math.atan(0.5 / focal) * 360 / Math.PI, shift: Vector2 = [-x * h / w, y];
  const position = plus(mean, applied(flipped(axes), offset), -radius), target = plus(position, axes[2], radius * offset[2]);
  const nearest = normalized.reduce((z, { point }) => min(z, dot(axes[2], point) + offset[2]), Infinity);
  const clip: Vector2 = [radius * nearest / 100, max(100000, 10 * radius * (offset[2] + 1))];
  const camera = cameras.from({ position, target, up: times(axes[1], -1), frame, angle, shift, clip });
  return lensFault(camera) ?? { camera, rms };
}

export function fitProjector(matches: readonly Match[], frame: Vector2): Fit {
  const n = matches.length, fail = (fault: string) => ({ camera: null, fault });
  if (!n) return fail("Pick 6 points on more than one face");
  for (let i = 0; i < n; i++) for (let j = 0; j < i; j++) {
    const a = matches[i], b = matches[j];
    if (!hypot(...minus(a.point, b.point)) || hypot(...minus(a.pixel, b.pixel)) < 1e-5) return fail(`Points ${j + 1} and ${i + 1} overlap`);
  }
  if (n < 6) return fail(`Pick ${6 - n} more point${n === 5 ? "" : "s"} on the model`);
  const fit = estimate(matches, frame);
  if (n > 6 && (typeof fit === "string" || fit.rms > 0.01)) {
    const options = matches.flatMap((_, i) => {
      const other = estimate(matches.toSpliced(i, 1), frame);
      return typeof other === "string" ? [] : [{ ...other, i }];
    }).sort((a, b) => a.rms - b.rms);
    const [best, next] = options;
    if (best && (!next || best.rms * 1.5 < next.rms) && (typeof fit === "string" || best.rms < fit.rms / 2)) {
      const { camera, i, rms } = best, { point, pixel } = matches[i], predicted = project(viewOf(camera), point);
      if (predicted.depth <= 0) return fail(behind);
      if (hypot(...minus(pixel, predicted.position)) > max(1, 4 * rms)) return { camera, excluded: i, fault: `Point ${i + 1} is off. Using the other ${n - 1}` };
    }
  }
  return typeof fit === "string" ? fail(fit) : { camera: fit.camera, fault: null };
}
