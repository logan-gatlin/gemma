import { readFileSync } from "node:fs";
import { word } from "../site/shapes.js";
import { around, camera } from "../site/stage.js";
import { png } from "./png.js";

const { abs, ceil, cos, exp, floor, hypot, max, min, round, sin, sqrt } = Math, [given, folder, WIDE = 1888] = process.argv.slice(2), FINE = 2, DEEP = 0.75, EDGE = 0.09, TURN = 2.399963;
const text = JSON.parse(readFileSync(`${given}/letters.json`, "utf8")), unit = WIDE * 0.9 / text.width, high = 5.6 * unit, tall = round(0.98 * high), from = around([0, 1.4, 0], 30, 0, 0.15);
const { eye } = camera({ from, to: [0, 1.4, 0], pin: [0, 0, DEEP], at: [WIDE / 2, high - 1.25 * unit - 0.02 * high], unit, wide: WIDE, high });
const less = (a, b) => a.map((n, i) => n - b[i]), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const whole = a => { const far = hypot(...a); return a.map(n => n / far); }, mix = (a, b, t) => a + (b - a) * t, ease = (a, b, x) => { const t = max(0, min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

const light = whole([-0.75, 1, 0.85]), across = whole(cross([0, 1, 0], light)), above = cross(light, across), SUNS = 48, AIRS = 96, GROUND = [0.05, 0.13, 0.3], AIR = 0.5;
const suns = Array.from({ length: SUNS }, (_, i) => { const far = 0.13 * sqrt((i + 0.5) / SUNS), a = i * TURN; return whole(light.map((n, k) => n + across[k] * far * cos(a) + above[k] * far * sin(a))); });
const ways = Array.from({ length: AIRS }, (_, i) => { const y = 0.04 + 0.96 * (i + 0.5) / AIRS, a = i * TURN, flat = sqrt(1 - y * y); return [flat * cos(a), y, flat * sin(a)]; });
const weights = ways.map(way => 0.6 + 0.4 * way[1] + 0.45 * max(0, dot(way, whole([light[0], 0, light[2]])))), sum = ways.reduce((sum, way, i) => sum + way[1] * weights[i], 0), airs = ways.map((way, i) => [way, weights[i] * AIR / sum]);
const most = suns.reduce((sum, way) => sum + way[1], 0) / SUNS + AIR;

const solids = text.letters.map(({ rings }) => {
  const edges = Float64Array.from(rings.flatMap(flat => flat.flatMap((n, i) => i % 2 ? [] : [n, flat[i + 1], flat[(i + 2) % flat.length], flat[(i + 3) % flat.length]]))), xs = rings.flatMap(flat => flat.filter((_, i) => i % 2 === 0)), ys = rings.flatMap(flat => flat.filter((_, i) => i % 2));
  return { left: min(...xs), right: max(...xs), low: min(...ys), high: max(...ys), edges };
});
function blocked([x, y, z], [dx, dy, dz]) {
  let near = 1e-4, far = 60;
  for (const [p, d, low, high] of [[z, dz, -DEEP, DEEP], [y, dy, 0, 4]]) {
    if (abs(d) < 1e-9) { if (p < low || p > high) return false; continue; }
    const a = (low - p) / d, b = (high - p) / d;
    near = max(near, min(a, b)); far = min(far, max(a, b));
  }
  if (near >= far) return false;
  const ax = x + dx * near, ay = y + dy * near, bx = x + dx * far, by = y + dy * far, ux = bx - ax, uy = by - ay;
  for (const { left, right, low, high, edges } of solids) {
    if (max(ax, bx) < left || min(ax, bx) > right || max(ay, by) < low || min(ay, by) > high) continue;
    let inside = false;
    for (let i = 0; i < edges.length; i += 4) {
      const px = edges[i], py = edges[i + 1], qx = edges[i + 2], qy = edges[i + 3];
      if (py > ay !== qy > ay && ax < (qx - px) * (ay - py) / (qy - py) + px) inside = !inside;
      if ((ux * (py - ay) - uy * (px - ax)) * (ux * (qy - ay) - uy * (qx - ax)) < 0 && ((qx - px) * (ay - py) - (qy - py) * (ax - px)) * ((qx - px) * (by - py) - (qy - py) * (bx - px)) < 0) return true;
    }
    if (inside) return true;
  }
  return false;
}
function falls(spot, normal, front = false) {
  const out = EDGE / max(abs(normal[2]), hypot(normal[0], normal[1])) - EDGE, [near, wide] = [0.03, 0.06].map(by => front ? [spot[0], spot[1], DEEP + by] : spot.map((n, k) => n + normal[k] * (by + out)));
  let day = 0, open = 0, all = 0;
  for (const way of suns) { const d = dot(normal, way); if (d > 0 && !blocked(near, way)) day += d / SUNS; }
  for (const [way, weight] of airs) { const d = dot(normal, way) * weight; if (d > 0) { all += d; if (!blocked(wide, way)) open += d; } }
  return open || front || normal[2] < 0.3 ? { day, open, all } : falls(spot, normal, true);
}
const cream = [0xf7, 0xed, 0xd8].map(n => (n / 255) ** 2.2), GLOSS = 0.25, ROUGH = 1 - GLOSS;
function shade(spot, normal, { day, open: free, all }) {
  const open = all > 0.001 ? free / all : 1, sees = max(0, min(1, day / max(dot(normal, light), 0.08))), look = whole(less(from, spot)), low = 0.5 - 0.5 * normal[1], face = dot(normal, look);
  const shine = mix(0.04, 0.9, (1 - max(0, min(1, face))) ** 5) * mix(0.35, 1, GLOSS), back = normal.map((n, k) => 2 * face * n - look[k]), e = 0.05 + ROUGH * 0.7, ahead = dot(back, light), [u, v] = [across, above].map(way => abs(dot(back, way) / max(ahead, 0.001)));
  const lamp = ahead > 0 ? ease(0.42 + e, 0.42 - e, u) * ease(0.3 + e, 0.3 - e, v) : 0;
  return cream.map((base, k) => {
    const many = open / (1 - base * (1 - open) * 0.8), lit = [1, 0.965, 0.9][k] * day + [0.95, 0.99, 1.05][k] * all * many + GROUND[k] * low * mix(0.25, 1, ease(0, 1.4, spot[1])) * many + base * 0.07;
    const room = mix(GROUND[k] * 0.6, mix(0.42, [0.95, 0.98, 1.05][k], ease(-0.05, 0.9, back[1])), ease(-0.08 - ROUGH, 0.08 + ROUGH, back[1])) + lamp * sees * mix(9, 1.6, ROUGH) * [1, 0.98, 0.94][k];
    const out = base * lit * (1 - shine) + shine * room * mix(0.25, 1, open);
    return 255 * (out > 0.8 ? 0.8 + 0.2 * (1 - exp((0.8 - out) / 0.2)) : out) ** 0.4545;
  });
}

const across2 = WIDE * FINE, down = tall * FINE, depth = new Float32Array(across2 * down).fill(Infinity), spots = new Float32Array(across2 * down * 3), normals = new Float32Array(across2 * down * 3);
for (const { spots: corners, ways } of word(text, DEEP * 2, EDGE)) for (let i = 0; i < corners.length; i += 9) {
  const three = [0, 3, 6].map(k => {
    const p = corners.subarray(i + k, i + k + 3), [x, y, , w] = [0, 1, 2, 3].map(row => eye[row] * p[0] + eye[4 + row] * p[1] + eye[8 + row] * p[2] + eye[12 + row]);
    return { x: (x / w * 0.5 + 0.5) * across2, y: (0.5 - y / w * 0.5) * high * FINE, w, p, n: ways.subarray(i + k, i + k + 3) };
  }), [a, b, c] = three, area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
  if (area >= 0) continue;
  const [left, right, upper, lower] = [max(0, floor(min(a.x, b.x, c.x))), min(across2 - 1, ceil(max(a.x, b.x, c.x))), max(0, floor(min(a.y, b.y, c.y))), min(down - 1, ceil(max(a.y, b.y, c.y)))];
  for (let y = upper; y <= lower; y++) for (let x = left; x <= right; x++) {
    const u = ((b.x - x - 0.5) * (c.y - y - 0.5) - (c.x - x - 0.5) * (b.y - y - 0.5)) / area, v = ((c.x - x - 0.5) * (a.y - y - 0.5) - (a.x - x - 0.5) * (c.y - y - 0.5)) / area, t = 1 - u - v;
    if (u < 0 || v < 0 || t < 0) continue;
    const w = 1 / (u / a.w + v / b.w + t / c.w), i = y * across2 + x;
    if (w >= depth[i]) continue;
    depth[i] = w;
    for (let k = 0; k < 3; k++) { spots[i * 3 + k] = w * (u / a.w * a.p[k] + v / b.w * b.p[k] + t / c.w * c.p[k]); normals[i * 3 + k] = w * (u / a.w * a.n[k] + v / b.w * b.n[k] + t / c.w * c.n[k]); }
  }
}

const back = whole(less(from, [0, 1.4, 0])), right = whole(cross([0, 1, 0], back)), up = cross(back, right), pin = less([0, 0, DEEP], from), far = -dot(pin, back), blue = [0x1a, 0x44, 0x70], dark = [0.002, 0.008, 0.024].map(n => 255 * n ** 0.4545);
const floored = (x, y) => { const u = (x - WIDE / 2) / unit, v = (y - high + 1.25 * unit + 0.02 * high) / unit, way = right.map((n, k) => n * (u + dot(pin, right)) + up[k] * (dot(pin, up) - v) - back[k] * far), t = -from[1] / way[1]; return t > 0 ? from.map((n, k) => n + way[k] * t) : null; };
const EVERY = 2, over = ceil(WIDE / EVERY) + 1, under = ceil(tall / EVERY) + 1, shadow = Float32Array.from({ length: over * under }, (_, i) => {
  const x = i % over * EVERY, y = floor(i / over) * EVERY, spot = floored(x, y);
  if (!spot || abs(spot[0]) > 13 || abs(spot[2]) > 9) return 0;
  const { day, open } = falls(spot, [0, 1, 0]);
  return min(1, 1.25 * (1 - max(0, min(1, (day + open) / most)) ** 0.4545)) * ease(0, 0.09, 0.5 - abs(x / WIDE - 0.5)) * ease(0, 0.1, 1 - y / tall);
});
const bytes = Buffer.alloc(WIDE * tall * 4);
for (let y = 0; y < tall; y++) for (let x = 0; x < WIDE; x++) {
  const own = [0, 0, 0], met = [];
  for (let j = 0; j < FINE; j++) for (let i = 0; i < FINE; i++) {
    const at = (y * FINE + j) * across2 + x * FINE + i;
    if (depth[at] === Infinity) {
      const [u, v] = [(x + (i + 0.5) / FINE) / EVERY, (y + (j + 0.5) / FINE) / EVERY], [p, q] = [floor(u), floor(v)], get = (a, b) => shadow[b * over + a], a = mix(mix(get(p, q), get(p + 1, q), u - p), mix(get(p, q + 1), get(p + 1, q + 1), u - p), v - q);
      for (let k = 0; k < 3; k++) own[k] += mix(blue[k], dark[k], a);
      continue;
    }
    const spot = [...spots.subarray(at * 3, at * 3 + 3)], normal = whole([...normals.subarray(at * 3, at * 3 + 3)]);
    let same = met.find(one => dot(one.normal, normal) > 0.96 && hypot(...less(one.spot, spot)) < 0.05);
    if (!same) met.push(same = { normal, spot, light: falls(spot, normal) });
    const color = shade(spot, normal, same.light);
    for (let k = 0; k < 3; k++) own[k] += color[k];
  }
  bytes.set([...own.toReversed().map(n => round(n / FINE ** 2)), 255], (y * WIDE + x) * 4);
}
await Bun.write(`${folder}/title.png`, png({ columns: Number(WIDE), rows: tall, bytes }));
