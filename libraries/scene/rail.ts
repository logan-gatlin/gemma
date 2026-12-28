import type { Vector2, Vector4 } from "@gemma/core";
import { three } from "@gemma/graphics/matrices.ts";
import { stopAt, type Track } from "./trace.ts";

export interface Ring { readonly x: number; readonly y: number; readonly v: number; readonly left: Vector2; readonly right: Vector2 }
type Lean = readonly [from: Vector2, to: Vector2, sharp: number];
export interface Band { readonly left: Lean; readonly right: Lean; readonly inner: number; bend: number }
export interface Rail { readonly rings: readonly Ring[]; readonly bands: readonly Band[]; readonly length: number; readonly closed: boolean; readonly room: Vector2 }
const { PI, abs, atan2, ceil, cos, max, min, sin } = Math;
const miterLimit = 10;
const block = 8;

const turned = ([x, y]: Vector2, angle: number): Vector2 => [x * cos(angle) - y * sin(angle), x * sin(angle) + y * cos(angle)];

export function rail({ closed, length, sides }: Track, { join, steps, from = 0, to = length }: { readonly join: string; readonly steps: number; readonly from?: number; readonly to?: number }): Rail | null {
  const whole = closed && from <= 0 && to >= length, rings: Ring[] = [], bands: Band[] = [];
  const add = (ring: Ring, band?: Band) => {
    if (band) bands.push(band);
    rings.push(ring);
  };

  function corner(one: Ring, two: Ring) {
    const [ax, ay] = one.left, [bx, by] = two.left, angle = atan2(ax * by - ay * bx, ax * bx + ay * by);
    const middle = turned(one.left, angle / 2), lean = cos(angle / 2), inner = angle < 0 ? -1 : 1;
    const both = <T>(inside: T, outside: T) => inner > 0 ? { left: inside, right: outside } : { left: outside, right: inside };
    const ring = (way: Vector2): Ring => ({ x: one.x, y: one.y, v: one.v, ...both<Vector2>([0, 0], way) });
    const turn = (ring: Ring, [from, to]: readonly [Vector2, Vector2], outside: Lean) => add(ring, { ...both<Lean>([from, to, 1], outside), inner, bend: 0 });
    if (join === "Round") {
      const count = max(2, ceil(abs(angle) / (2 * PI / steps) - 1e-6));
      let before = one.left;
      for (let i = 1; i <= count; i++) {
        const next = i < count ? turned(one.left, angle * i / count) : two.left;
        turn(i < count ? ring(next) : two, [before, next], [before, next, 1]);
        before = next;
      }
      return;
    }
    const sharp = join === "Sharp" && lean >= 1 / miterLimit, flat: Lean = [middle, middle, lean], long = (n: number) => sharp ? n / lean : n * lean;
    turn(ring([long(middle[0]), long(middle[1])]), [one.left, middle], sharp ? [one.left, one.left, 1] : flat);
    turn(two, [middle, two.left], sharp ? [two.left, two.left, 1] : flat);
  }

  for (const { start, ruler, stops, corner: bent } of sides) {
    const end = start + ruler.length, low = max(from, start), high = min(to, end);
    if (!(low < high)) continue;
    const cut = (distance: number) => stopAt(ruler, distance - start);
    const own = [
      low === start ? stops[0] : cut(low), ...stops.filter(({ at }) => start + at > low && start + at < high),
      high === end ? stops[stops.length - 1] : cut(high),
    ].map(({ x, y, tx, ty, at }): Ring => ({ x, y, v: (start + at) / length, left: [0 - ty, tx], right: [0 - ty, tx] }));
    if (!rings.length) add(own[0]);
    else if (bent) corner(rings[rings.length - 1], own[0]);
    for (const ring of own.slice(1)) {
      const smooth: Lean = [rings[rings.length - 1].left, ring.left, 1];
      add(ring, { left: smooth, right: smooth, inner: 0, bend: 0 });
    }
  }
  if (!bands.length) return null;
  if (whole && sides[0].corner) {
    const [first] = rings, still: Lean = [first.left, first.left, 1];
    corner(rings[rings.length - 1], { ...first, v: 1 });
    rings.unshift(first), bands.unshift({ left: still, right: still, inner: bands[bands.length - 1].inner, bend: 0 });
  }
  bands.forEach((band, i) => {
    const a = rings[i], b = rings[i + 1], dx = b.x - a.x, dy = b.y - a.y, square = dx * dx + dy * dy;
    band.bend = band.inner || !square ? 0 : ((b.left[0] - a.left[0]) * dx + (b.left[1] - a.left[1]) * dy) / square;
  });
  const room = (side: number) => bands.some(({ inner }) => inner === side) ? 0 : 1 / max(0, ...bands.map(({ bend }) => -side * bend));
  return { rings, bands, length, closed: whole, room: [-room(-1), room(1)] };
}

export function column({ rings, bands, length, closed, room }: Rail, beside: number) {
  const count = bands.length, key = beside > 0 ? "left" : "right", folds = new Int8Array(count);
  const [x, y, v] = three(() => new Float64Array(count + 1));
  for (let i = 0; i <= count; i++) {
    const ring = rings[i], way = ring[key];
    x[i] = ring.x + beside * way[0], y[i] = ring.y + beside * way[1], v[i] = ring.v;
  }
  if (beside >= room[0] && beside <= room[1]) return { x, y, v, folds };
  const back = bands.map(({ inner, bend }) => inner ? inner * beside > 0 : beside * bend < -1), first = closed ? back.indexOf(false) : 0;
  if (first < 0) {
    for (const [line, key] of [[x, "x"], [y, "y"]] as const) line.fill(rings.reduce((sum, ring, i) => sum + (i && ring[key]), 0) / count);
    return { x, y, v, folds };
  }
  const at = (i: number) => closed ? ((i % count) + count) % count : i;
  const reach = 20 * abs(beside) / length, share = (a: number, b: number) => (rings[at(b)].v - rings[at(a)].v + 1) % 1;
  function crossing(l: number, r: number) {
    if (closed && r >= l + count - 1) return null;
    const a = at(l), b = at(l + 1), c = at(r), d = at(r + 1), ux = x[b] - x[a], uy = y[b] - y[a], wx = x[d] - x[c], wy = y[d] - y[c];
    const area = ux * wy - uy * wx, dx = x[c] - x[a], dy = y[c] - y[a], f = (dx * wy - dy * wx) / area, g = (dx * uy - dy * ux) / area;
    return f >= 0 && f <= 1 && g >= 0 && g <= 1 ? { l, r, f, g, x: x[a] + f * ux, y: y[a] + f * uy } : null;
  }
  function blocks(next: number, step: number, near: (k: number) => boolean) {
    const found: { readonly own: readonly number[]; readonly box: Vector4 }[] = [];
    return (k: number) => {
      while (found.length <= k && near(next)) {
        const own: number[] = [], box: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
        for (; own.length < block && near(next); next += step) if (!back[at(next)]) {
          own.push(next);
          for (const ring of [at(next), at(next + 1)]) {
            box[0] = min(box[0], x[ring]), box[1] = min(box[1], y[ring]);
            box[2] = max(box[2], x[ring]), box[3] = max(box[3], y[ring]);
          }
        }
        if (own.length) found.push({ own, box });
      }
      return found.at(k);
    };
  }
  const apart = (a: Vector4, b: Vector4) => a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3];
  function meet(low: number, high: number) {
    const before = blocks(low - 1, -1, l => l >= (closed ? high - count : 0) && share(l + 1, low) <= reach);
    const after = blocks(high, 1, r => r < (closed ? low + count : count) && share(high, r) <= reach);
    for (let m = 0; before(m) || after(m); m++) {
      let best = null as (NonNullable<ReturnType<typeof crossing>> & { readonly far: number }) | null;
      const search = (i: number, j: number) => {
        const left = before(i), right = after(j);
        if (!left || !right || apart(left.box, right.box)) return;
        left.own.forEach((l, a) => right.own.forEach((r, b) => {
          const p = i * block + a, q = j * block + b, far = max(p, q) + min(p, q) / 1e6, found = !(best && far >= best.far) && crossing(l, r);
          if (found) best = { ...found, far };
        }));
      };
      for (let k = 0; k < m; k++) search(m, k), search(k, m);
      search(m, m);
      if (best) return best;
    }
  }
  const pivot = (i: number) => bands[at(i)].inner ? 0 : 1 / abs(bands[at(i)].bend);
  for (let low = first; low < first + count; low++) {
    if (!back[at(low)]) continue;
    let high = low;
    while (high < first + count && back[at(high)]) high++;
    const found = meet(low, high);
    if (found) {
      const { l, r, f, g } = found, a = at(l), b = at(r), c = at(l + 1);
      const enter = v[a] + f * (v[a + 1] - v[a]), leave = v[b] + g * (v[b + 1] - v[b]);
      for (let i = l + 1; i <= r; i++) {
        x[at(i)] = found.x, y[at(i)] = found.y;
        if (i < r) back[at(i)] = false, folds[at(i)] = 0;
      }
      if (c) v[c] = enter;
      if (b) v[b] = leave;
    } else if (high > low + 1) {
      const middle = (low + high) >> 1, ring = rings[at(middle)], [mx, my] = ring[key];
      const part = Math.sign(beside) * min(abs(beside), pivot(middle - 1), pivot(middle));
      for (let i = low + 1; i < high; i++) x[at(i)] = ring.x + part * mx, y[at(i)] = ring.y + part * my;
      folds[at(low)] = 1, folds[at(high - 1)] = -1;
    }
    low = high - 1;
  }
  if (closed) x[count] = x[0], y[count] = y[0];
  return { x, y, v, folds };
}
