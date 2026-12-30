import type { Picture, Vector2, Vector4, Range } from "@gemma/core";
import { clamp, memo, patiently } from "@gemma/core/internal.ts";
import { foreseePass, pass } from "./shading.ts";

interface Sample { readonly shift: Vector2; readonly weak: boolean }
export interface Spot {
  readonly path: readonly (readonly [Range<0, 1>, Range<0, 1>])[];
  readonly radius: Range<0.00001, 0.2>;
  readonly clone: boolean;
  readonly source: Vector2;
  readonly sample?: Sample;
}
interface Patch { readonly path: Vector2[]; readonly radius: number }
export interface Picked { readonly key: string; readonly offset: Vector2; readonly sample?: Sample }
const { ceil, cos, floor, hypot, max, min, PI, round, sin } = Math;
const tile = 32;

const compare = `input image: texture;
input offsets: array<vec2f>;
input border: array<vec2f>;
input inside: array<vec2f>;
fn lightAt(p: vec2i) -> vec4f {
  let c = textureLoad(image, p, 0);
  return vec4f(sqrt(max(c.rgb / max(c.a, 1e-5), vec3f(0))), c.a);
}
fn draw(at: vec2f) -> vec4f {
  let delta = vec2i(offsets[i32(at.x)]);
  let bounds = vec2i(textureDimensions(image)) - 1;
  var mean = vec3f(0);
  var squares = 0.0;
  var slope = 0.0;
  var total = 0.0;
  for (var i = 0; i < insideCount; i++) {
    let p = vec2i(inside[i]);
    if (textureLoad(image, p + delta, 0).a < 0.9 * textureLoad(image, p, 0).a) { return vec4f(65504, 0, 0, 1); }
  }
  for (var i = 0; i < borderCount; i += 2) {
    let p = vec2i(border[i]);
    let q = clamp(p + delta, vec2i(0), bounds);
    let a = lightAt(p);
    let b = lightAt(q);
    let diff = a.rgb - b.rgb;
    let next = vec2i(border[i + 1]);
    let c = lightAt(next);
    let d = lightAt(clamp(next + delta, vec2i(0), bounds));
    let change = diff - (c.rgb - d.rgb);
    let w = min(a.a, b.a);
    mean += diff * w;
    squares += dot(diff, diff) * w + abs(a.a - b.a);
    slope += dot(change, change) * min(w, min(c.a, d.a));
    total += w;
  }
  let n = max(total, 0.001);
  let mismatch = max(0.0, (squares + 0.5 * slope) / n - dot(mean / n, mean / n));
  let cost = mismatch + 0.02 * dot(mean / n, mean / n);
  return vec4f(1000 * cost, 1000 * mismatch, total, 1);
}`;

const repair = `input image: texture;
input cells: array<f32>;
input lines: array<vec2f>;
input brushes: array<vec2f>;
fn nearest(p: vec2f, i: i32) -> vec2f {
  let line = vec4f(lines[i], lines[i + 1]);
  let axis = line.zw - line.xy;
  return line.xy + axis * saturate(dot(axis, p - line.xy) / max(1e-9, dot(axis, axis)));
}
fn cell(p: vec2f) -> i32 {
  return i32(p.y / ${tile}) * i32(ceil(size.x / ${tile})) + i32(p.x / ${tile});
}
fn covered(p: vec2f) -> bool {
  let k = cell(p);
  for (var i = i32(cells[k]); i < i32(cells[k + 1]); i += 2) {
    if (distance(nearest(p, i), p) < brushes[i + 1].x * 0.94) { return true; }
  }
  return false;
}
fn draw(at: vec2f) -> vec4f {
  let k = cell(at);
  var center = at;
  var best = 1.0;
  var brush = vec4f(0);
  for (var i = i32(cells[k]); i < i32(cells[k + 1]); i += 2) {
    let point = nearest(at, i);
    let d = distance(at, point) / brushes[i + 1].x;
    if (d < 1 && (abs(brushes[i + 1].y) > abs(brush.w) || d < best)) {
      brush = vec4f(brushes[i], brushes[i + 1]);
      center = point;
      best = d;
    }
  }
  let old = textureLoad(image, vec2i(at), 0);
  if (best >= 1) { return old; }
  let limit = vec2i(size) - 1;
  let shift = vec2i(brush.xy);
  let sample = textureLoad(image, clamp(vec2i(at) + shift, vec2i(0), limit), 0);
  if (sample.a <= 1e-6) { return old; }
  var result = sample;
  if (brush.w > 0) {
    var change = vec3f(0);
    var total = 0.0;
    for (var i = 0; i < 16; i++) {
      let angle = f32(i) * 0.3926990817;
      let dir = vec2f(cos(angle), sin(angle));
      let edge = center + dir * (1.08 * brush.z + 0.5);
      if (any(edge < vec2f(0)) || any(edge >= size) || covered(edge)) { continue; }
      let p = vec2i(edge);
      let q = p + shift;
      if (any(q < vec2i(0)) || any(q > limit)) { continue; }
      let a = textureLoad(image, p, 0);
      let b = textureLoad(image, q, 0);
      let delta = (edge - at) / brush.z;
      let range = (sample.rgb - b.rgb) / (0.12 + length(sample.rgb) + length(b.rgb));
      let weight = min(a.a, b.a) / ((0.2 + dot(delta, delta)) * (1 + 24 * dot(range, range)));
      change += (a.rgb / max(a.a, 1e-6) - b.rgb / max(b.a, 1e-6)) * weight;
      total += weight;
    }
    result = vec4f((sample.rgb / max(sample.a, 1e-6) + change / max(total, 1e-6)) * old.a, old.a);
  }
  return mix(old, result, 1 - smoothstep(0.71, 1.0, best));
}`;

function points({ path, radius }: Patch) {
  const samples: Vector2[] = [path[0]];
  let length = 0;
  for (let i = 1; i < path.length; i++) length += hypot(path[i][0] - path[i - 1][0], path[i][1] - path[i - 1][1]);
  const pitch = max(1, radius * 0.65, length / 36);
  let next = pitch;
  for (let i = 1; i < path.length; i++) {
    const [x, y] = path[i - 1], dx = path[i][0] - x, dy = path[i][1] - y, size = hypot(dx, dy);
    for (; next < size; next += pitch) samples.push([x + next * dx / size, y + next * dy / size]);
    next -= size;
  }
  if (path.length > 1) samples.push(path[path.length - 1]);
  return samples;
}

function search(image: Picture, patch: Patch, saved?: Sample): () => Sample {
  const { width, height } = image, { radius } = patch, centers = points(patch);
  const inside = (x: number, y: number, r: number) => centers.some(([u, v], i) => {
    const end = centers[i + 1] ?? centers[i], dx = end[0] - u, dy = end[1] - v;
    const t = clamp(((x - u) * dx + (y - v) * dy) / (dx * dx + dy * dy || 1));
    return (x - u - t * dx) ** 2 + (y - v - t * dy) ** 2 < r * r;
  });
  const possible = (dx: number, dy: number) => !centers.some(([x, y]) =>
    x + dx < min(x, radius) || x + dx >= max(width - radius, x + 0.5) ||
    y + dy < min(y, radius) || y + dy >= max(height - radius, y + 0.5) || inside(x + dx, y + dy, 1.9 * radius));
  const short = min(width, height);
  if (saved && possible(round(saved.shift[0] * short), round(saved.shift[1] * short))) return () => saved;
  const tried = new Set<number>(), offsets: Vector2[] = [];
  const add = (x: number, y: number) => {
    const dx = round(x), dy = round(y), key = dx * 131072 + dy;
    if (tried.has(key)) return;
    tried.add(key);
    if (possible(dx, dy)) offsets.push([dx, dy]);
  };
  for (const distance of [2.25, 2.7, 3.2, 4, 5, 6.5]) for (let i = 0; i < 48; i++) {
    const angle = i * PI / 24;
    add(cos(angle) * distance * radius, sin(angle) * distance * radius);
  }
  const [x, y] = centers[0];
  const fallback = offsets[0] ?? [x > width / 2 ? -2 * radius : 2 * radius, y > height / 2 ? -2 * radius : 2 * radius];
  if (saved) {
    const distance = ([x, y]: Vector2) => hypot(x / short - saved.shift[0], y / short - saved.shift[1]);
    const [dx, dy] = offsets.sort((a, b) => distance(a) - distance(b))[0] ?? fallback;
    return () => ({ shift: [dx / short, dy / short], weak: true });
  }
  const border: Vector2[] = [], probes: Vector2[] = [];
  for (const [x, y] of centers) {
    const count = min(192, max(40, ceil(radius * 9)));
    for (const r of [radius + 0.4, radius + 2.5]) for (let i = 0; i < count; i++) {
      const a = 2 * PI * i / count, u = x + r * cos(a), v = y + r * sin(a);
      if (u < 0 || u >= width || v < 0 || v >= height || inside(u, v, radius)) continue;
      const step = max(1.5, radius * 0.12);
      border.push([u, v], [clamp(u + step * cos(a), 0, width - 1), clamp(v + step * sin(a), 0, height - 1)]);
    }
    const step = max(1, ceil(radius * Math.sqrt(centers.length) / 15));
    for (let j = -floor(radius); j <= radius; j += step) for (let i = -floor(radius); i <= radius; i += step) {
      if (i * i + j * j < radius * radius && x + i >= 0 && x + i < width && y + j >= 0 && y + j < height) probes.push([x + i, y + j]);
    }
    probes.push([x, y]);
  }
  const choices: { cost: number; delta: Vector2; weak: boolean }[] = [];
  let pending: Picture | undefined, step = max(1, round(radius / 5));
  return (): Sample => {
    while (offsets.length && border.length) {
      pending ??= pass(compare, { image, border, offsets: offsets.slice(), inside: probes, size: [offsets.length, 1] }).image;
      const { data } = pending;
      pending = undefined;
      offsets.forEach((delta, i) => {
        const cost = data[4 * i] + 0.025 * hypot(...delta) / radius;
        choices.push({ cost, delta, weak: data[4 * i + 1] > 14 || data[4 * i + 2] < border.length / 4 });
      });
      choices.sort((a, b) => a.cost - b.cost);
      offsets.length = 0;
      if (!step || choices[0].cost < 0.06 && !choices[0].weak) break;
      for (const { delta: [u, v] } of choices.slice(0, 14)) {
        for (let i = -2; i <= 2; i++) for (let j = -2; j <= 2; j++) add(u + i * step, v + j * step);
      }
      step = floor(step / 2);
    }
    const [dx, dy] = choices[0]?.delta ?? fallback;
    return { shift: [dx / short, dy / short], weak: choices[0]?.weak ?? true };
  };
}

export const warm = () => foreseePass(() => [compare, repair]);

function pixels({ width, height }: Picture, { path, radius }: Spot): Patch {
  return { path: path.map(([x, y]) => [x * width, y * height]), radius: max(1, radius * min(width, height)) };
}

export function choose(image: Picture, spot: Spot) {
  return patiently(search(image, pixels(image, spot)));
}

function bounds(path: readonly Vector2[], reach: number): Vector4 {
  let left = Infinity, right = -Infinity, top = Infinity, bottom = -Infinity;
  for (const [x, y] of path) {
    left = min(left, x);
    right = max(right, x);
    top = min(top, y);
    bottom = max(bottom, y);
  }
  return [left - reach, top - reach, right + reach, bottom + reach];
}

interface Stroke extends Patch { readonly shift: Vector2; readonly clone: boolean; readonly box: Vector4 }

function apply(image: Picture, strokes: Stroke[]) {
  const { width, height } = image, columns = ceil(width / tile), rows = ceil(height / tile);
  const bins: { line: Vector4; brush: Vector4 }[][] = Array.from({ length: columns * rows }, () => []);
  strokes.forEach(({ path, radius, shift, clone }, i) => {
    const brush: Vector4 = [...shift, radius, (i + 1) * (clone ? -1 : 1)];
    for (let j = 0; j < max(1, path.length - 1); j++) {
      const [x, y] = path[j], [u, v] = path[j + 1] ?? path[j], line: Vector4 = [x, y, u, v];
      const start = (a: number, b: number) => max(0, floor((min(a, b) - radius) / tile));
      const end = (a: number, b: number, n: number) => clamp(floor((max(a, b) + radius) / tile), 0, n - 1);
      for (let r = start(y, v); r <= end(y, v, rows); r++) for (let c = start(x, u); c <= end(x, u, columns); c++) bins[r * columns + c].push({ line, brush });
    }
  });
  const lines: Vector2[] = [], brushes: Vector2[] = [], cells = [0];
  for (const bin of bins) {
    for (const { line, brush } of bin) {
      lines.push([line[0], line[1]], [line[2], line[3]]);
      brushes.push([brush[0], brush[1]], [brush[2], brush[3]]);
    }
    cells.push(lines.length);
  }
  return pass(repair, { image, cells, lines, brushes }).image;
}

function plan(input: Picture, spots: readonly Spot[], previous: readonly Picked[]) {
  const { width, height } = input, short = min(width, height);
  const picked: Picked[] = [], batch: Stroke[] = [];
  let image = input, pending: ReturnType<typeof search> | undefined;
  return () => {
    for (let i = picked.length; i < spots.length; i++) {
      const spot = spots[i], { source, clone } = spot, patch = pixels(input, spot), { path, radius } = patch;
      const key = JSON.stringify([spot.path, spot.radius, source, spot.sample]);
      const saved = spot.sample ?? (previous[i]?.key === key ? previous[i] : previous.find(p => p.key === key))?.sample;
      const manual = source[0] >= 0;
      let sample = !manual && saved ? search(input, patch, saved)() : undefined;
      const [x, y] = path[0];
      let dx = round(manual ? source[0] * width - x : (sample?.shift[0] ?? 0) * short);
      let dy = round(manual ? source[1] * height - y : (sample?.shift[1] ?? 0) * short);
      const reach = (!manual && !sample ? 10 : 1.2) * radius + 2;
      const [l, t, r, b] = bounds(path, reach);
      const overlaps = ({ box: [x, y, u, v] }: Stroke) =>
        (l <= u && r >= x && t <= v && b >= y) || (l + dx <= u && r + dx >= x && t + dy <= v && b + dy >= y);
      if (batch.some(overlaps)) {
        image = apply(image, batch);
        batch.length = 0;
      }
      if (!manual && !sample) {
        pending ??= search(image, patch);
        sample = pending();
        pending = undefined;
        dx = round(sample.shift[0] * short);
        dy = round(sample.shift[1] * short);
      }
      batch.push({ ...patch, shift: [dx, dy], clone, box: bounds(path, radius) });
      picked.push({ key, offset: [dx / width, dy / height], sample });
    }
    return { image: batch.length ? apply(image, batch) : image, picked };
  };
}

interface Run { key?: string; next?: ReturnType<typeof plan>; result?: { image: Picture; picked: Picked[] } }
const runs = memo((): Run => ({}));

export function mend(image: Picture, spots: readonly Spot[], previous: readonly Picked[]) {
  const run = runs(image), key = JSON.stringify([spots, previous.map(p => [p.key, p.sample])]);
  if (run.key !== key) {
    run.next = plan(image, spots, previous);
    run.result = undefined;
    run.key = key;
  }
  if (run.next) {
    run.result = run.next();
    run.next = undefined;
  }
  return run.result!;
}
