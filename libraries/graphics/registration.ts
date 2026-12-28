import type { Size, Vector2 } from "@gemma/core";

export interface Plane extends Size { readonly data: Float32Array }
interface Match { x: number; y: number; u: number; v: number }
type Map = readonly number[];
const { abs, floor, hypot, max, min, round, sqrt } = Math;

export function project(h: Map, x: number, y: number): Vector2 {
  const z = h[6] * x + h[7] * y + 1;
  return [(h[0] * x + h[1] * y + h[2]) / z, (h[3] * x + h[4] * y + h[5]) / z];
}

function half({ width, height, data }: Plane) {
  const w = width >> 1, h = height >> 1, small = new Float32Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = 2 * (y * width + x);
    small[y * w + x] = (data[i] + data[i + 1] + data[i + width] + data[i + width + 1]) / 4;
  }
  return { width: w, height: h, data: small };
}

export function pyramid(image: Plane) {
  const levels = [image];
  while (max(image.width, image.height) > 144 && min(image.width, image.height) >= 96) levels.unshift(image = half(image));
  return levels;
}

function landmarks({ data, width, height }: Plane, broad: boolean) {
  const points: Vector2[] = [], step = max(6, floor(max(width, height) / (broad ? 11 : 18))), skip = max(2, floor(step / 12));
  for (let top = 4; top < height - 4; top += step) for (let left = 4; left < width - 4; left += step) {
    let peak = 1e-9, best: Vector2 | undefined;
    for (let y = top; y < min(height - 4, top + step); y += skip) for (let x = left; x < min(width - 4, left + step); x += skip) {
      let xx = 0, xy = 0, yy = 0;
      for (let j = -2; j <= 2; j++) for (let k = -2; k <= 2; k++) {
        const i = (y + j) * width + x + k, u = data[i + 1] - data[i - 1], v = data[i + width] - data[i - width];
        xx += u * u;
        xy += u * v;
        yy += v * v;
      }
      const score = (xx * yy - xy * xy) / (xx + yy + 1e-12);
      if (score > peak) {
        peak = score;
        best = [x, y];
      }
    }
    if (best) points.push(best);
  }
  return points;
}

function search(a: Plane, b: Plane, x: number, y: number, cx: number, cy: number, range: number) {
  const { data, width, height } = b, patch = new Float32Array(49);
  let sum = 0, energy = 0;
  for (let i = 0; i < 49; i++) sum += patch[i] = a.data[(y - 3 + floor(i / 7)) * width + x - 3 + i % 7];
  for (let i = 0; i < 49; i++) energy += (patch[i] -= sum / 49) ** 2;
  function score(u: number, v: number) {
    let total = 0, squares = 0, cross = 0;
    for (let j = 0, p = 0; j < 7; j++) {
      const start = (v + j - 3) * width + u - 3;
      for (let k = 0; k < 7; k++) {
        const value = data[start + k];
        total += value;
        squares += value * value;
        cross += value * patch[p++];
      }
    }
    return cross / sqrt(max(1e-20, energy * (squares - total * total / 49)));
  }
  let peak = 0.78, u = 0, v = 0;
  for (let j = max(4, round(cy) - range); j <= min(height - 5, round(cy) + range); j++)
    for (let i = max(4, round(cx) - range); i <= min(width - 5, round(cx) + range); i++) {
      const value = score(i, j);
      if (value > peak) {
        peak = value;
        u = i;
        v = j;
      }
    }
  if (!u) return null;
  const west = score(u - 1, v), east = score(u + 1, v), north = score(u, v - 1), south = score(u, v + 1);
  const xx = 2 * peak - west - east, yy = 2 * peak - north - south;
  const xy = (score(u - 1, v + 1) + score(u + 1, v - 1) - score(u - 1, v - 1) - score(u + 1, v + 1)) / 4;
  const det = 2 * (xx * yy - xy * xy);
  if (det <= 1e-8) return null;
  const dx = (yy * (east - west) - xy * (south - north)) / det, dy = (xx * (south - north) - xy * (east - west)) / det;
  return hypot(dx, dy) <= 1 ? { x, y, u: u + dx, v: v + dy } : null;
}

function error(h: Map, { x, y, u, v }: Match) {
  const z = h[6] * x + h[7] * y + 1;
  return ((h[0] * x + h[1] * y + h[2]) / z - u) ** 2 + ((h[3] * x + h[4] * y + h[5]) / z - v) ** 2;
}

function consensus(matches: Match[], radius: number) {
  let best: Map | undefined, peak = 0;
  for (const [i, a] of matches.entries()) for (let k = 0; k < i; k++) {
    const b = matches[k], x = b.x - a.x, y = b.y - a.y, length = x * x + y * y;
    if (length < 64) continue;
    const s = (x * (b.u - a.u) + y * (b.v - a.v)) / length, t = (x * (b.v - a.v) - y * (b.u - a.u)) / length;
    if (s < 0.6 || s > 1.55 || abs(t) > 0.55) continue;
    const h = [s, -t, a.u - s * a.x + t * a.y, t, s, a.v - t * a.x - s * a.y, 0, 0];
    let score = 0;
    for (const match of matches) score += max(0, 1 - error(h, match) / (radius * radius));
    if (score > peak) {
      peak = score;
      best = h;
    }
  }
  return best;
}

function fit(matches: Match[], guess: Map, radius: number, perspective: boolean) {
  const n = perspective ? 8 : 4, rows = Array.from({ length: n }, () => new Float64Array(n + 1));
  function add(row: number[], weight: number) {
    for (let i = 0; i < n; i++) for (let j = 0; j <= n; j++) rows[i][j] += row[i] * row[j] * weight;
  }
  for (const match of matches) {
    const weight = max(0, 1 - error(guess, match) / (radius * radius)) ** 2;
    if (!weight) continue;
    const { x, y, u, v } = match;
    add(perspective ? [x, y, 1, 0, 0, 0, -x * u, -y * u, u] : [x, -y, 1, 0, u], weight);
    add(perspective ? [0, 0, 0, x, y, 1, -x * v, -y * v, v] : [y, x, 0, 1, v], weight);
  }
  for (let i = 0; i < n; i++) {
    const pivot = rows[i][i];
    if (pivot < 1e-7) return guess;
    for (let j = i; j <= n; j++) rows[i][j] /= pivot;
    for (let k = 0; k < n; k++) if (k !== i) {
      const amount = rows[k][i];
      for (let j = i; j <= n; j++) rows[k][j] -= amount * rows[i][j];
    }
  }
  const h = rows.map(row => row[n]), [s, t, u, v] = h;
  return perspective ? h : [s, -t, u, t, s, v, 0, 0];
}

function reliable(matches: Match[], h: Map, radius: number, size: Size) {
  const { width, height } = size, good = matches.filter(m => error(h, m) < radius * radius);
  if (good.length < max(6, matches.length * 0.24)) return false;
  let xx = 0, xy = 0, yy = 0, u = 0, v = 0;
  for (const { x, y } of good) {
    const a = x / width, b = y / height;
    u += a;
    v += b;
    xx += a * a;
    yy += b * b;
    xy += a * b;
  }
  const n = good.length;
  return ((xx - u * u / n) * (yy - v * v / n) - (xy - u * v / n) ** 2) / (n * n) > 0.00025 &&
    abs(h[6] * width) + abs(h[7] * height) < 0.8;
}

function refine(a: Plane, b: Plane, h: Map, points: Vector2[]) {
  const matches: Match[] = [], { width, height } = a, warped = new Float32Array(49);
  for (const [x, y] of points) {
    let total = 0, squares = 0, sum = 0, cross = 0, valid = true;
    for (let i = 0; i < 49; i++) {
      const px = x + i % 7 - 3, py = y + floor(i / 7) - 3, [u, v] = project(h, px + 0.5, py + 0.5);
      const left = floor(u - 0.5), top = floor(v - 0.5), k = top * width + left;
      if (left < 0 || left >= width - 1 || top < 0 || top >= height - 1) { valid = false; break; }
      const dx = u - left - 0.5, dy = v - top - 0.5, d = b.data, value = a.data[py * width + px];
      const w = warped[i] = (d[k] * (1 - dx) + d[k + 1] * dx) * (1 - dy) + (d[k + width] * (1 - dx) + d[k + width + 1] * dx) * dy;
      sum += w;
      total += value;
      squares += value * value;
      cross += value * w;
    }
    const gain = (cross - sum * total / 49) / (squares - total * total / 49);
    if (!valid || !(gain > 0.005)) continue;
    let xx = 0, yy = 0, xy = 0, ex = 0, ey = 0, energy = 0;
    for (let i = 0; i < 49; i++) {
      const k = (y + floor(i / 7) - 3) * width + x + i % 7 - 3, d = a.data;
      const gx = (d[k + 1] - d[k - 1]) / 2, gy = (d[k + width] - d[k - width]) / 2;
      const e = (warped[i] - sum / 49) / gain - (d[k] - total / 49);
      xx += gx * gx;
      xy += gx * gy;
      yy += gy * gy;
      ex += e * gx;
      ey += e * gy;
      energy += e * e;
    }
    const det = xx * yy - xy * xy;
    if (det < 1e-14 || energy > 0.16 * (squares - total * total / 49)) continue;
    const [u, v] = project(h, x + 0.5 - (yy * ex - xy * ey) / det, y + 0.5 - (xx * ey - xy * ex) / det);
    matches.push({ x: x + 0.5, y: y + 0.5, u, v });
  }
  return matches.length >= 12 && reliable(matches, h, 0.6, a) ? fit(matches, h, 0.6, !!(h[6] || h[7])) : h;
}

function sample({ width, data }: Plane, x: number, y: number) {
  const i = floor(x) + floor(y) * width, u = x - floor(x), v = y - floor(y);
  return (data[i] * (1 - u) + data[i + 1] * u) * (1 - v) + (data[i + width] * (1 - u) + data[i + width + 1] * u) * v;
}

function agreement(a: Plane, b: Plane, h: Map, center = false) {
  const { width, height } = a, pitch = max(2, floor(sqrt(width * height / 1600)));
  let n = 0, count = 0, x = 0, y = 0, xx = 0, yy = 0, xy = 0;
  const u = center ? (round(h[2]) - h[2]) / 2 : 0, v = center ? (round(h[5]) - h[5]) / 2 : 0;
  for (let j = 1; j < height - 2; j += pitch) for (let i = 1; i < width - 2; i += pitch) {
    count++;
    const p = i + u, q = j + v, z = 1 + h[6] * (p + 0.5) + h[7] * (q + 0.5);
    const s = (h[0] * (p + 0.5) + h[1] * (q + 0.5) + h[2]) / z - 0.5;
    const t = (h[3] * (p + 0.5) + h[4] * (q + 0.5) + h[5]) / z - 0.5;
    if (s < 0 || t < 0 || s >= width - 1 || t >= height - 1) continue;
    const l = sample(a, p, q), r = sample(b, s, t);
    n++;
    x += l;
    y += r;
    xx += l * l;
    yy += r * r;
    xy += l * r;
  }
  if (n < count * 0.4) return -1;
  return (n * xy - x * y) / sqrt(max(1e-15, (n * xx - x * x) * (n * yy - y * y))) - 0.15 * (1 - n / count);
}

function nearby(a: Plane, b: Plane) {
  let h: Map = [1, 0, 0, 0, 1, 0, 0, 0], score = agreement(a, b, h);
  for (let pitch = 1; pitch >= 1 / 128; pitch /= 2) {
    const r = pitch === 1 ? 6 : 1, [, , x, , , y] = h;
    for (let i = -r; i <= r; i++) for (let j = -r; j <= r; j++) {
      if (!i && !j) continue;
      const shift = [1, 0, x + i * pitch, 0, 1, y + j * pitch, 0, 0];
      const value = agreement(a, b, shift, true);
      if (value > score) {
        score = value;
        h = shift;
      }
    }
    if (score < 0.9) break;
  }
  return { h, score };
}

export function register(reference: readonly Plane[], other: readonly Plane[], step = 1) {
  const a = reference.at(-1)!, b = other.at(-1)!;
  if (landmarks(a, true).length < 6) return null;
  const small = nearby(a, b);
  let best = small.h;
  if (small.score < 0.9995) {
    const wide = across(reference, other), quality = wide ? agreement(a, b, wide) : -1;
    if (wide && quality > 0.3 && (small.score < 0.97 || quality > small.score)) best = wide;
    else if (small.score < 0.97) return null;
  }
  const [s, t, u, p, q, v, g, k] = best;
  return [s, t, u * step, p, q, v * step, g / step, k / step];
}

function across(reference: readonly Plane[], other: readonly Plane[]) {
  let h: Map | undefined;
  for (let i = 0; i < reference.length; i++) {
    const a = reference[i], b = other[i], { width, height } = a;
    const points = landmarks(a, !h), range = h ? 3 : min(40, round(max(width, height) * 0.32));
    const matches: Match[] = [];
    for (const [x, y] of points) {
      const [u, v] = h ? project(h, x + 0.5, y + 0.5) : [x + 0.5, y + 0.5];
      const m = search(a, b, x, y, u - 0.5, v - 0.5, range);
      if (m) matches.push({ x: x + 0.5, y: y + 0.5, u: m.u + 0.5, v: m.v + 0.5 });
    }
    const seed: Map | undefined = h ?? consensus(matches, 2.5);
    if (!seed || matches.length < points.length * 0.18) return null;
    let guess: Map = seed;
    for (const radius of [3, 1.6, 0.9, 0.65]) {
      const simple = fit(matches, guess, radius, false);
      const full = matches.length >= 14 ? fit(matches, guess, radius, true) : simple;
      const cost = (map: Map) => matches.reduce((sum, match) => sum + min(radius * radius, error(map, match)), 0);
      guess = cost(full) + 0.4 * radius * radius < cost(simple) && reliable(matches, full, radius, a) ? full : simple;
    }
    if (!reliable(matches, guess, i ? 0.85 : 1.2, a)) return null;
    if (i === reference.length - 1) {
      for (let k = 0; k < 5; k++) guess = refine(a, b, guess, points);
      const [u, v] = project(guess, width / 2, height / 2);
      const dx = round(u - width / 2), dy = round(v - height / 2);
      const exact = matches.filter(m => hypot(m.u - m.x - dx, m.v - m.y - dy) < 0.12);
      if (exact.length > matches.length * 0.45 && reliable(exact, guess, 0.5, a)) guess = [1, 0, dx, 0, 1, dy, 0, 0];
    }
    const [s, t, u, p, q, v, g, k] = guess, scale = i === reference.length - 1 ? 1 : 2;
    h = [s, t, u * scale, p, q, v * scale, g / scale, k / scale];
  }
  return h ?? null;
}
