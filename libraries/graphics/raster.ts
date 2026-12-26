import type { Numbers } from "@gemma/core";

const { abs, floor, max, min } = Math;
const maxCuts = 24;
const thin = 1 / 64;
const near = 1e-6;
const X = 0, Y = 1, SLOPE = 2, END = 3, FAR = 4, WAY = 5, size = 6;

export class Edges {
  readonly height: number;
  count = 0;
  data = new Float64Array(size * 256);
  constructor(height: number) {
    this.height = height;
  }
  add(x0: number, y0: number, x1: number, y1: number) {
    let way = 1;
    if (y0 > y1) way = -1, [x0, y0, x1, y1] = [x1, y1, x0, y0];
    if (y0 === y1) way = 0;
    if (y1 <= 0 || y0 >= this.height || (!way && y0 === floor(y0)) || !(y0 <= y1)) return;
    const at = size * this.count++;
    if (at === this.data.length) {
      const wider = new Float64Array(2 * at);
      wider.set(this.data);
      this.data = wider;
    }
    this.data[at + X] = x0;
    this.data[at + Y] = y0;
    this.data[at + SLOPE] = way ? (x1 - x0) / (y1 - y0) : 0;
    this.data[at + END] = y1;
    this.data[at + FAR] = x1;
    this.data[at + WAY] = way;
  }
  ring(points: readonly Numbers[], scale: number, dx: number, dy: number) {
    const n = points.length;
    if (n < 2) return;
    let px = scale * points[n - 1][0] + dx, py = dy - scale * points[n - 1][1];
    for (let i = 0; i < n; i++) {
      const x = scale * points[i][0] + dx, y = dy - scale * points[i][1];
      this.add(px, py, x, y);
      px = x, py = y;
    }
  }
}

export function scan(edges: Edges, width: number, height: number, span: (y: number, from: number, to: number, share: number) => void) {
  const { data, count } = edges;
  if (!count) return;
  const first = new Int32Array(height).fill(-1), next = new Int32Array(count);
  let top = height, bottom = 0;
  for (let e = count - 1; e >= 0; e--) {
    const y = max(0, floor(data[size * e + Y]));
    next[e] = first[y], first[y] = e;
    top = min(top, y), bottom = max(bottom, data[size * e + END]);
  }
  bottom = min(height, Math.ceil(bottom));
  const live = new Int32Array(count), low = new Float64Array(count), high = new Float64Array(count);
  const tall = new Float64Array(count);
  const order = new Int32Array(count), upper = new Float64Array(count), lower = new Float64Array(count);
  const cuts = new Float64Array(maxCuts + 2), turns = new Float64Array(maxCuts);
  const places = new Int32Array(count), depth = new Int32Array(count);
  let crossed = new Int32Array(64);
  const change = new Float64Array(width + 2);
  let lives = 0, left = width, right = -1;

  function shade(x0: number, x1: number, part: number) {
    let a = min(x0, x1), b = max(x0, x1);
    if (a >= width) return;
    if (b > width) part *= (width - a) / (b - a), b = width;
    if (a < 0) {
      const out = b > 0 ? part * a / (a - b) : part;
      left = 0, right = max(right, 0);
      change[0] += out;
      if (b <= 0) return;
      part -= out, a = 0;
    }
    const i = floor(a), j = floor(b);
    left = min(left, i), right = max(right, j + 1);
    if (i === j) {
      const over = part * ((a + b) / 2 - i);
      change[i] += part - over, change[i + 1] += over;
      return;
    }
    const slope = part / (b - a), start = i + 1 - a, end = b - j;
    let done = slope * start * start / 2;
    change[i] += done;
    for (let k = i + 1; k < j; k++) {
      const here = slope * (k + 0.5 - a);
      change[k] += here - done;
      done = here;
    }
    const here = part - slope * end * end / 2;
    change[j] += here - done;
    change[j + 1] += part - here;
  }

  function sort(a: number, b: number, from: number, to: number) {
    const middle = (from + to) / 2;
    let n = 0;
    for (let i = a; i < b; i++) {
      const e = live[i], at = size * e, y0 = data[at + Y], y1 = data[at + END];
      if (y0 > middle || y1 <= middle) continue;
      const x = data[at + X], slope = data[at + SLOPE];
      const above = x + slope * (max(from, y0) - y0), below = x + slope * (min(to, y1) - y0), key = above + below;
      let k = n++;
      while (k && upper[k - 1] + lower[k - 1] > key) {
        order[k] = order[k - 1], upper[k] = upper[k - 1], lower[k] = lower[k - 1];
        k--;
      }
      order[k] = e, upper[k] = above, lower[k] = below;
    }
    return n;
  }

  function fill(n: number, part: number, outside: number) {
    for (let i = 0, winding = outside; i < n; i++) {
      const before = winding;
      winding += data[size * order[i] + WAY];
      if (!before) shade(upper[i], lower[i], part);
      else if (!winding) shade(upper[i], lower[i], -part);
    }
  }

  function crossings(n: number, from: number, to: number, outside: number) {
    let pairs = 0;
    for (const x of [upper, lower]) for (let i = 0; i < n; i++) {
      let k = i;
      for (; k && x[places[k - 1]] > x[i] + near; k--) {
        if (2 * pairs === crossed.length) {
          const wider = new Int32Array(4 * pairs);
          wider.set(crossed);
          crossed = wider;
        }
        crossed[2 * pairs] = places[k] = places[k - 1], crossed[2 * pairs++ + 1] = i;
      }
      places[k] = i;
    }
    if (!pairs) return 0;
    for (let i = 0, winding = outside; i < n; i++) {
      const before = winding;
      winding += data[size * order[i] + WAY];
      depth[i] = min(abs(before), abs(winding));
    }
    for (let i = 0; i < 2 * pairs; i++) depth[crossed[i]]--;
    let count = 0;
    for (let pair = 0; pair < pairs; pair++) {
      const i = crossed[2 * pair], k = crossed[2 * pair + 1];
      if (depth[i] > 0 || depth[k] > 0) continue;
      const up = upper[i] - upper[k], down = lower[i] - lower[k], part = up / (up - down), height = from + (to - from) * part;
      if (!(min(height - from, to - height) > thin / 4)) continue;
      const x = upper[i] + (lower[i] - upper[i]) * part;
      let least = outside, most = outside;
      for (let m = 0; m < n; m++) {
        const off = upper[m] + (lower[m] - upper[m]) * part - x, way = data[size * order[m] + WAY];
        if (off > near) continue;
        if (off < -near || way < 0) least += way;
        if (off < -near || way > 0) most += way;
      }
      if (least > 0 || most < 0) continue;
      let at = count;
      while (at && turns[at - 1] > height) at--;
      if ((at && height - turns[at - 1] < thin / 4) || (at < count && turns[at] - height < thin / 4)) continue;
      if (count === maxCuts) {
        for (let i = 0; i < maxCuts; i++) turns[i] = from + (to - from) * (i + 1) / (maxCuts + 1);
        break;
      }
      turns.copyWithin(at + 1, at, count++);
      turns[at] = height;
    }
    return count;
  }

  function band(a: number, b: number, from: number, to: number, outside: number) {
    const n = sort(a, b, from, to), count = to - from > thin ? crossings(n, from, to, outside) : 0;
    if (!count) return fill(n, to - from, outside);
    for (let i = 0, start = from; i <= count; i++) {
      const end = i < count ? turns[i] : to;
      fill(sort(a, b, start, end), end - start, outside);
      start = end;
    }
  }

  function bands(a: number, b: number, y: number, outside: number) {
    let n = 1;
    cuts[0] = y;
    for (let i = a; i < b && n <= maxCuts; i++) {
      const at = size * live[i];
      for (let side = Y; side <= END && n <= maxCuts; side += END - Y) {
        const cut = data[at + side];
        if (cut <= y || cut >= y + 1) continue;
        let k = n;
        while (cuts[k - 1] > cut) k--;
        if (cut - cuts[k - 1] < near || (k < n && cuts[k] - cut < near)) continue;
        cuts.copyWithin(k + 1, k, n++);
        cuts[k] = cut;
      }
    }
    if (n > maxCuts) {
      for (let i = 0; i < maxCuts; i++) fill(sort(a, b, y + i / maxCuts, y + (i + 1) / maxCuts), 1 / maxCuts, outside);
      return;
    }
    cuts[n] = y + 1;
    for (let i = 0; i < n; i++) band(a, b, cuts[i], cuts[i + 1], outside);
  }

  for (let y = top; y < bottom; y++) {
    for (let e = first[y]; e >= 0; e = next[e]) live[lives++] = e;
    for (let i = 0; i < lives; i++) {
      const e = live[i], at = size * e, x = data[at + X], y0 = data[at + Y], y1 = data[at + END];
      const above = y0 < y ? x + data[at + SLOPE] * (y - y0) : x;
      const below = y1 > y + 1 ? x + data[at + SLOPE] * (y + 1 - y0) : data[at + FAR];
      const a = min(above, below);
      let k = i;
      for (; k && low[k - 1] > a; k--) {
        live[k] = live[k - 1], low[k] = low[k - 1], high[k] = high[k - 1], tall[k] = tall[k - 1];
      }
      live[k] = e, low[k] = a, high[k] = max(above, below), tall[k] = min(y + 1, y1) - max(y, y0);
    }
    let winding = 0, sum = 0, at = 0;
    for (let i = 0, j; i < lives && low[i] < width; i = j) {
      const way = data[size * live[i] + WAY];
      let reach = high[i], alone = way !== 0, whole = tall[i], net = way * tall[i];
      for (j = i + 1; j < lives && low[j] <= reach + near; j++) {
        const other = data[size * live[j] + WAY];
        reach = max(reach, high[j]);
        alone &&= other === way;
        whole += tall[j], net += other * tall[j];
      }
      if (alone && whole < 1 + near) {
        const sign = !winding ? 1 : winding + way ? 0 : -1;
        if (sign) for (let k = i; k < j; k++) shade(low[k], high[k], sign * tall[k]);
      } else {
        bands(i, j, y, winding);
      }
      winding += Math.round(net);
      const last = j === lives || low[j] >= width, ahead = last ? width : max(0, floor(low[j]));
      if (!last && ahead <= right) continue;
      const tone = () => sum > 0.9995 ? 1 : sum, end = min(width, right + 1);
      if (left < end) {
        if (at < left && sum > 0.0005) span(y, at, left, tone());
        for (at = left; at < end; at++) {
          sum += change[at];
          change[at] = 0;
          if (sum > 0.0005) span(y, at, at + 1, tone());
        }
      }
      if (at < ahead && sum > 0.0005) span(y, at, ahead, tone());
      at = max(at, ahead);
      left = width, right = -1;
    }
    change[width] = change[width + 1] = 0;
    let kept = 0;
    for (let i = 0; i < lives; i++) if (data[size * live[i] + END] > y + 1) live[kept++] = live[i];
    lives = kept;
  }
}
