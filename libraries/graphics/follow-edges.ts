const { abs, acos, ceil, hypot, max, min } = Math;
const speck = 8, bent = 0.45, folded = 2.6, sharp = 0.65, soft = 0.3, hard = 0.6, flat = 0.4, coarse = 0.5, reach = 10, near = 1.5;

export interface Levels { readonly data: Uint8Array; readonly width: number; readonly height: number; readonly threshold: number }
export interface Traced { readonly knots: Float64Array; readonly ends: Int32Array }

let seen = new Uint8Array(0);

class Points {
  x = new Float64Array(1024);
  y = new Float64Array(1024);
  length = 0;
  push(x: number, y: number) {
    if (this.length === this.x.length) for (const axis of ["x", "y"] as const) {
      const wider = new Float64Array(2 * this.length);
      wider.set(this[axis]);
      this[axis] = wider;
    }
    this.x[this.length] = x;
    this.y[this.length++] = y;
  }
}

function edges({ data, width, height, threshold }: Levels, found: (points: Points, area: number, crisp: boolean) => void) {
  const stride = 4 * ceil(width / 4), cut = max(0.5, min(254.5, 255 * threshold)), words = new Uint32Array(data.buffer, data.byteOffset, stride * height / 4), used: number[] = [], points = new Points();
  if (seen.length < data.length) seen = new Uint8Array(data.length);
  const level = (x: number, y: number) => x < 0 || y < 0 || x >= width || y >= height ? -1 : data[y * stride + x];
  function follow(left: number, top: number) {
    let x = left, y = top, dx = -1, dy = 0, area = 0, halves = 0, all = 0, px = 0, py = 0;
    points.length = 0;
    do {
      const own = data[y * stride + x], other = level(x + dx, y + dy), part = other < 0 ? 0.5 : (own - cut) / (own - other);
      if (dx < 0) {
        seen[y * stride + x] = 1;
        used.push(y * stride + x);
      }
      const u = x + 0.5 + dx * part - width / 2, v = height / 2 - y - 0.5 - dy * part;
      all++;
      if (abs(part - 0.5) < 0.02) halves++;
      if (!points.length || abs(u - px) + abs(v - py) > 1e-6) {
        if (points.length) area += px * v - u * py;
        points.push(u, v);
        px = u, py = v;
      }
      const tx = dy, ty = -dx, ahead = level(x + tx, y + ty), across = level(x + dx + tx, y + dy + ty);
      if (across >= cut && (ahead >= cut || own + max(0, other) + max(0, ahead) + across >= 4 * cut)) {
        x += dx + tx, y += dy + ty;
        dx = -tx, dy = -ty;
      } else if (ahead >= cut) x += tx, y += ty;
      else dx = tx, dy = ty;
    } while (x !== left || y !== top || dx !== -1);
    area += px * points.y[0] - points.x[0] * py;
    if (abs(area) >= 2 * speck) found(points, area / 2, halves > 0.8 * all);
  }
  for (let y = 0; y < height; y++) {
    const row = y * stride;
    let inside = false;
    for (let x = 0; x < width; x++) {
      if (!(x & 3)) {
        const same = inside ? 0xffffffff : 0;
        while (x < width && words[(row + x) >> 2] === same) x += 4;
        if (x >= width) break;
      }
      const now = data[row + x] >= cut;
      if (now && !inside && !seen[row + x]) follow(x, y);
      inside = now;
    }
  }
  for (const at of used) seen[at] = 0;
}

function polygon({ x, y, length: n }: Points) {
  const kept = new Uint8Array(n), stack: number[] = [];
  let far = 0, most = -1;
  for (let i = 1; i < n; i++) {
    const d = (x[i] - x[0]) ** 2 + (y[i] - y[0]) ** 2;
    if (d > most) most = d, far = i;
  }
  kept[0] = kept[far] = 1;
  stack.push(0, far, far, n);
  while (stack.length) {
    const b = stack.pop()!, a = stack.pop()!, end = b % n, ux = x[end] - x[a], uy = y[end] - y[a], long = ux * ux + uy * uy;
    let worst = coarse * coarse, at = -1;
    for (let i = a + 1; i < b; i++) {
      const vx = x[i] - x[a], vy = y[i] - y[a], t = long ? max(0, min(1, (vx * ux + vy * uy) / long)) : 0, d = (vx - t * ux) ** 2 + (vy - t * uy) ** 2;
      if (d > worst) worst = d, at = i;
    }
    if (at < 0) continue;
    kept[at] = 1;
    stack.push(a, at, at, b);
  }
  const list: number[] = [];
  for (let i = 0; i < n; i++) if (kept[i]) list.push(i);
  return { kept, list };
}

interface Corner { readonly at: number; readonly x: number; readonly y: number; readonly turn: number }
interface Spot { readonly x: number; readonly y: number; readonly a: number; readonly b: number }

function axis(x: number, y: number, xx: number, xy: number, yy: number): Spot | null {
  const share = (xx - yy) / 2, root = hypot(share, xy), a = share < 0 ? xy : share + root, b = share < 0 ? root - share : xy, long = hypot(a, b);
  return long < 1e-9 ? null : { x, y, a: a / long, b: b / long };
}

function arm({ x, y, length: n }: Points, kept: Uint8Array, from: number, way: 1 | -1, least: number) {
  let length = 0, count = 0, sx = 0, sy = 0, i = from;
  const us: number[] = [], vs: number[] = [], ds: number[] = [];
  while (count < n - 1 && length < reach) {
    const next = (i + way + n) % n;
    length += hypot(x[next] - x[i], y[next] - y[i]);
    i = next, count++;
    us.push(x[i] - x[from]), vs.push(y[i] - y[from]), ds.push(length);
    if (kept[i] && length >= least) break;
  }
  const first = min(1, length / 4);
  let sum = 0, middle = 0, xx = 0, xy = 0, yy = 0;
  for (let k = 0; k < us.length; k++) if (ds[k] >= first) sum++, sx += us[k], sy += vs[k], middle += ds[k];
  if (!sum) return null;
  sx /= sum, sy /= sum;
  for (let k = 0; k < us.length; k++) if (ds[k] >= first) {
    const u = us[k] - sx, v = vs[k] - sy;
    xx += u * u, xy += u * v, yy += v * v;
  }
  const line = axis(sx, sy, xx, xy, yy), long = hypot(sx, sy);
  if (!line && !long) return null;
  const a = line?.a ?? sx / long, b = line?.b ?? sy / long, sign = a * sx + b * sy < 0 ? -1 : 1;
  return { x: sx, y: sy, a: sign * a, b: sign * b, middle: middle / sum, length };
}

function cornersOf(points: Points, crisp: boolean): Corner[] {
  const { kept, list } = polygon(points), { x, y, length: n } = points, found: Corner[] = [], least = crisp ? 5 : 3;
  for (const at of list) {
    const back = arm(points, kept, at, -1, least), on = arm(points, kept, at, 1, least);
    if (!back || !on) continue;
    const turn = acos(max(-1, min(1, -(back.a * on.a + back.b * on.b))));
    if (turn < bent) continue;
    const cross = back.a * on.b - back.b * on.a, t = ((on.x - back.x) * on.b - (on.y - back.y) * on.a) / cross, u = back.x + t * back.a, v = back.y + t * back.b, over = hypot(u, v);
    const fold = turn > folded;
    if (!fold && over > sharp * (back.middle + on.middle) / 8 * turn) continue;
    const free = !fold && over <= near;
    found.push({ at, x: x[at] + (free ? u : 0), y: y[at] + (free ? v : 0), turn });
  }
  return found.filter(({ at, turn }) => !found.some(other => {
    const apart = min((other.at - at + n) % n, (at - other.at + n) % n);
    return other.at !== at && apart <= (max(turn, other.turn) > folded ? 4 : 2) && (other.turn > turn || other.turn === turn && other.at < at);
  }));
}

function between({ x, y, length: n }: Points, from: Corner, to: Corner, end: number, room = 1) {
  const roomOf = ({ turn }: Corner) => turn > folded ? 3 * room - 1 : room;
  let low = from.at + 1, high = end - 1;
  const close = (corner: Corner, i: number) => hypot(x[i % n] - corner.x, y[i % n] - corner.y) < roomOf(corner);
  while (high - low > 2 && close(from, low)) low++;
  while (high - low > 2 && close(to, high)) high--;
  return { low, high };
}

function lineIn({ x, y, length: n }: Points, low: number, high: number, allowed: number) {
  const count = high - low + 1;
  let sx = 0, sy = 0, xx = 0, xy = 0, yy = 0;
  if (count < 3) return null;
  for (let i = low; i <= high; i++) sx += x[i % n] / count, sy += y[i % n] / count;
  for (let i = low; i <= high; i++) {
    const u = x[i % n] - sx, v = y[i % n] - sy;
    xx += u * u, xy += u * v, yy += v * v;
  }
  const line = axis(sx, sy, xx, xy, yy);
  for (let i = low; line && i <= high; i++) if (abs((x[i % n] - sx) * line.b - (y[i % n] - sy) * line.a) > allowed) return null;
  return line;
}

function met(corner: Corner, before: Spot | null, after: Spot | null): readonly [Corner, Corner] {
  const far = corner.turn > folded ? 3 * near : near, moved = (x: number, y: number) => hypot(x - corner.x, y - corner.y) > far ? corner : { ...corner, x, y };
  const onto = ({ x, y, a, b }: Spot) => {
    const t = (corner.x - x) * a + (corner.y - y) * b;
    return moved(x + t * a, y + t * b);
  };
  const cross = before && after ? before.a * after.b - before.b * after.a : 0;
  if (before && after && abs(cross) > 0.2) {
    const t = ((after.x - before.x) * after.b - (after.y - before.y) * after.a) / cross, one = moved(before.x + t * before.a, before.y + t * before.b);
    return [one, one];
  }
  const one = before ? onto(before) : after ? onto(after) : corner, two = after ? onto(after) : one;
  return hypot(two.x - one.x, two.y - one.y) < 0.5 ? [one, one] : [one, two];
}

function fitter(points: Points, allowed: number, out: (s: Spot, u: number, v: number, w: number, z: number) => void) {
  const { x: xs, y: ys, length: n } = points;
  let ts = new Float64Array(256);
  const at = (i: number) => i % n;

  function local(i: number, low: number, high: number): Spot {
    const cx = xs[at(i)], cy = ys[at(i)];
    for (let room = 24; ; room >>= 1) {
      const from = max(low, i - room), to = min(high, i + room), ux = xs[at(to)] - xs[at(from)], uy = ys[at(to)] - ys[at(from)], long = hypot(ux, uy) || 1, a = ux / long, b = uy / long;
      let s0 = 0, s1 = 0, s2 = 0, s3 = 0, s4 = 0, v0 = 0, v1 = 0, v2 = 0;
      for (let k = from; k <= to; k++) {
        const dx = xs[at(k)] - cx, dy = ys[at(k)] - cy, t = dx * a + dy * b, v = dy * a - dx * b, tt = t * t;
        s0++, s1 += t, s2 += tt, s3 += tt * t, s4 += tt * tt, v0 += v, v1 += v * t, v2 += v * tt;
      }
      const c0 = s2 * s4 - s3 * s3, c1 = s2 * s3 - s1 * s4, c2 = s1 * s3 - s2 * s2, whole = s0 * c0 + s1 * c1 + s2 * c2;
      if (s0 < 4 || abs(whole) < 1e-9 * s0 * s2 * s4) {
        if (room > 3) continue;
        return { x: cx, y: cy, a, b };
      }
      const off = (v0 * c0 + v1 * c1 + v2 * c2) / whole, slope = (v0 * c1 + v1 * (s0 * s4 - s2 * s2) + v2 * (s1 * s2 - s0 * s3)) / whole, bow = (v0 * c2 + v1 * (s1 * s2 - s0 * s3) + v2 * (s0 * s2 - s1 * s1)) / whole;
      let good = true;
      if (room > 3) for (let k = from; k <= to && good; k++) {
        const dx = xs[at(k)] - cx, dy = ys[at(k)] - cy, t = dx * a + dy * b;
        good = abs(dy * a - dx * b - off - slope * t - bow * t * t) <= allowed;
      }
      if (!good) continue;
      const side = max(-1, min(1, off)), tilt = hypot(1, slope);
      return { x: cx - side * b, y: cy + side * a, a: (a - slope * b) / tilt, b: (b + slope * a) / tilt };
    }
  }

  function leave(x: number, y: number, from: number, way: 1 | -1, most: number): Spot {
    for (let count = min(16, most); ; count >>= 1) {
      let s2 = 0, s3 = 0, s4 = 0, x1 = 0, x2 = 0, y1 = 0, y2 = 0, d = 0, px = x, py = y;
      for (let k = 0; k < count; k++) {
        const i = at(from + way * k), u = xs[i], v = ys[i];
        d += hypot(u - px, v - py), px = u, py = v;
        const dd = d * d;
        s2 += dd, s3 += dd * d, s4 += dd * dd, x1 += d * (u - x), y1 += d * (v - y), x2 += dd * (u - x), y2 += dd * (v - y);
      }
      const whole = s2 * s4 - s3 * s3, thin = count < 4 || abs(whole) < 1e-9 * s2 * s4;
      const a = thin ? x1 / s2 : (x1 * s4 - x2 * s3) / whole, b = thin ? y1 / s2 : (y1 * s4 - y2 * s3) / whole;
      const c = thin ? 0 : (x2 * s2 - x1 * s3) / whole, e = thin ? 0 : (y2 * s2 - y1 * s3) / whole;
      let good = true;
      d = 0, px = x, py = y;
      for (let k = 0; k < count && good && count > 4; k++) {
        const i = at(from + way * k), u = xs[i], v = ys[i];
        d += hypot(u - px, v - py), px = u, py = v;
        good = hypot(x + d * (a + d * c) - u, y + d * (b + d * e) - v) <= 2 * allowed;
      }
      if (!good) continue;
      const long = hypot(a, b);
      return { x, y, a: long ? way * a / long : way, b: long ? way * b / long : 0 };
    }
  }

  function curve(p: Spot, q: Spot, low: number, high: number, depth: number, first: number, last: number) {
    const count = high - low + 1, dx = q.x - p.x, dy = q.y - p.y, chord = hypot(dx, dy);
    if (count < 2 || depth > 24) {
      const third = chord / 3;
      return out(p, third * p.a, third * p.b, -third * q.a, -third * q.b);
    }
    if (ts.length < count) ts = new Float64Array(2 * count);
    let long = 0, px = p.x, py = p.y;
    for (let i = 0; i < count; i++) {
      const u = xs[at(low + i)], v = ys[at(low + i)];
      long += hypot(u - px, v - py);
      ts[i] = long;
      px = u, py = v;
    }
    long += hypot(q.x - px, q.y - py);
    let worst = Infinity, split = low + (count >> 1);
    if (chord > 0.6 * long) {
      for (let i = 0; i < count; i++) ts[i] /= long;
      let l = 0, m = 0;
      for (let turn = 0; turn < 4; turn++) {
        let aa = 0, ab = 0, bb = 0, ax = 0, bx = 0;
        const dot = -(p.a * q.a + p.b * q.b);
        for (let i = 0; i < count; i++) {
          const t = ts[i], s = 1 - t, b1 = 3 * s * s * t, b2 = 3 * s * t * t, b3 = t * t * (t + 3 * s);
          const u = xs[at(low + i)] - p.x - b3 * dx, v = ys[at(low + i)] - p.y - b3 * dy;
          aa += b1 * b1, ab += b1 * b2, bb += b2 * b2;
          ax += b1 * (u * p.a + v * p.b), bx -= b2 * (u * q.a + v * q.b);
        }
        ab *= dot;
        const whole = aa * bb - ab * ab;
        l = whole > 1e-9 * aa * bb ? (ax * bb - bx * ab) / whole : 0, m = whole > 1e-9 * aa * bb ? (aa * bx - ab * ax) / whole : 0;
        if (!(l > 0.02 * chord && m > 0.02 * chord) || l + m > 3 * long) l = m = chord / 3;
        const x1 = l * p.a, y1 = l * p.b, x2 = dx - m * q.a, y2 = dy - m * q.b;
        worst = 0;
        for (let i = 0; i < count; i++) {
          const t = ts[i], s = 1 - t, b1 = 3 * s * s * t, b2 = 3 * s * t * t, b3 = t * t * t;
          const u = b1 * x1 + b2 * x2 + b3 * dx - xs[at(low + i)] + p.x, v = b1 * y1 + b2 * y2 + b3 * dy - ys[at(low + i)] + p.y;
          const e = 3 * s * s, f = 6 * s * t, g = 3 * t * t, vx = e * x1 + f * (x2 - x1) + g * (dx - x2), vy = e * y1 + f * (y2 - y1) + g * (dy - y2);
          const speed = vx * vx + vy * vy, along = u * vx + v * vy, d = u * u + v * v - (speed ? along * along / speed : 0);
          if (d > worst) worst = d, split = low + i;
          if (speed) ts[i] = max(0, min(1, t - along / speed));
        }
        if (worst <= allowed * allowed) return out(p, l * p.a, l * p.b, -m * q.a, -m * q.b);
        if (worst > 36 * allowed * allowed) break;
      }
    }
    const edge = min(3, (count - 1) >> 1);
    split = max(low + edge, min(high - edge, split));
    const middle = local(split, first, last);
    curve(p, middle, low, split - 1, depth + 1, first, last);
    curve(middle, q, split + 1, high, depth + 1, first, last);
  }

  return {
    run(from: Corner, to: Corner, end: number, line: boolean) {
      const { low, high } = between(points, from, to, end), count = high - low + 1;
      if (line || count < 1) return out({ x: from.x, y: from.y, a: 0, b: 0 }, 0, 0, 0, 0);
      curve(leave(from.x, from.y, low, 1, count), leave(to.x, to.y, high, -1, count), low, high, 0, low, high);
    },
    ring() {
      let far = 0, most = 0;
      for (let i = 1; i < n; i++) {
        const d = (xs[i] - xs[0]) ** 2 + (ys[i] - ys[0]) ** 2;
        if (d > most) most = d, far = i;
      }
      const span = n >> 1, start = local(n, n - span, n + span), spot = local(far + n, far + n - span, far + n + span);
      curve(start, spot, 1, far - 1, 0, 0, n);
      curve(spot, start, far + 1, n - 1, 0, 0, n);
    },
  };
}

export function trace(levels: Levels): Traced {
  const loops: { readonly area: number; readonly knots: number[] }[] = [];
  edges(levels, (points, area, crisp) => {
    const knots: number[] = [], rough = cornersOf(points, crisp), count = rough.length, allowed = crisp ? hard : soft;
    let ix = 0, iy = 0;
    const { run, ring } = fitter(points, allowed, ({ x, y }, ox, oy, nx, ny) => {
      knots.push(x, y, ix, iy, ox, oy);
      ix = nx, iy = ny;
    });
    const endOf = (i: number) => rough[(i + 1) % count].at + (i + 1 < count ? 0 : points.length);
    const lines = rough.map((corner, i) => {
      const { low, high } = between(points, corner, rough[(i + 1) % count], endOf(i), 1.5);
      return lineIn(points, low, high, max(flat, allowed));
    });
    const corners = rough.map((corner, i) => met(corner, lines[(i + count - 1) % count], lines[i]));
    if (count) corners.forEach(([into, from], i) => {
      if (into !== from) run(into, from, into.at, true);
      run(from, corners[(i + 1) % count][0], endOf(i), !!lines[i]);
    });
    else ring();
    knots[2] = ix, knots[3] = iy;
    if (knots.length > 6) loops.push({ area: abs(area), knots });
  });
  loops.sort((a, b) => b.area - a.area);
  const knots = new Float64Array(loops.reduce((sum, { knots }) => sum + knots.length, 0)), ends = new Int32Array(loops.length);
  let end = 0;
  loops.forEach(({ knots: own }, i) => {
    for (const n of own) knots[end++] = Math.round(n * 1e4) / 1e4 + 0;
    ends[i] = end;
  });
  return { knots, ends };
}
