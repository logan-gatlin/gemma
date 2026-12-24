import { glance, gp } from "@gemma/core";

const check = 8, paper = "#e9ebeb", squares = "#969fa2";
const most = 1500;
const hex = Array.from({ length: 256 }, (_, n) => n.toString(16).padStart(2, "0"));

function shrink({ width, height }, data, columns, rows) {
  const cells = new Float32Array(4 * columns * rows);
  const spots = (count, size) => {
    const each = Math.min(4, Math.ceil(size / count));
    return Int32Array.from({ length: count * each }, (_, i) => Math.floor((i + 0.5) * size / (count * each)));
  };
  const across = spots(columns, width).map(n => 4 * n), down = spots(rows, height);
  const dx = across.length / columns, dy = down.length / rows, taps = dx * dy;
  for (let row = 0, cell = 0; row < rows; row++) for (let x = 0; x < across.length; cell += 4) {
    let r = 0, g = 0, b = 0, sum = 0;
    for (const end = x + dx; x < end; x++) for (let y = row * dy, last = y + dy; y < last; y++) {
      const pixel = 4 * width * down[y] + across[x], alpha = data[pixel + 3];
      if (alpha === 0) continue;
      r += data[pixel] * alpha;
      g += data[pixel + 1] * alpha;
      b += data[pixel + 2] * alpha;
      sum += alpha;
    }
    if (sum === 0) continue;
    cells[cell] = r / sum;
    cells[cell + 1] = g / sum;
    cells[cell + 2] = b / sum;
    cells[cell + 3] = sum / taps;
  }
  return cells;
}

const opaque = 254.5;
const level = n => n > 0 ? n < 255 ? Math.round(n) : 255 : 0;
const colorOf = n => "#" + hex[n >>> 16] + hex[n >>> 8 & 255] + hex[n & 255];

function trace(cells, columns, rows, slack) {
  const parts = [];
  let above = new Array(columns).fill(null), here = new Array(columns).fill(null);
  for (let row = 0; row < rows; row++) {
    for (let from = 0, to; from < columns; from = to) {
      const start = 4 * (row * columns + from), alpha = cells[start + 3];
      to = from + 1;
      here[from] = null;
      if (alpha < 0.5) continue;
      const r = cells[start], g = cells[start + 1], b = cells[start + 2];
      let lowR = -8 * slack, lowG = lowR, lowB = lowR, highR = 8 * slack, highG = highR, highB = highR;
      if (alpha >= opaque) for (let at = start + 4; to < columns && cells[at + 3] >= opaque; to++, at += 4) {
        const run = to - from, riseR = cells[at] - r, riseG = cells[at + 1] - g, riseB = cells[at + 2] - b;
        const r0 = (riseR - slack) / run, r1 = (riseR + slack) / run, g0 = (riseG - slack) / run, g1 = (riseG + slack) / run;
        const b0 = (riseB - slack) / run, b1 = (riseB + slack) / run;
        if (r0 > highR || r1 < lowR || g0 > highG || g1 < lowG || b0 > highB || b1 < lowB) break;
        if (r0 > lowR) lowR = r0;
        if (r1 < highR) highR = r1;
        if (g0 > lowG) lowG = g0;
        if (g1 < highG) highG = g1;
        if (b0 > lowB) lowB = b0;
        if (b1 < highB) highB = b1;
        here[to] = null;
      }
      const run = to - from, flat = run === 1;
      const slopeR = flat || lowR <= 0 && highR >= 0 ? 0 : (lowR + highR) / 2;
      const slopeG = flat || lowG <= 0 && highG >= 0 ? 0 : (lowG + highG) / 2;
      const slopeB = flat || lowB <= 0 && highB >= 0 ? 0 : (lowB + highB) / 2;
      const left = level(r - slopeR / 2) << 16 | level(g - slopeG / 2) << 8 | level(b - slopeB / 2), far = run - 0.5;
      const right = level(r + slopeR * far) << 16 | level(g + slopeG * far) << 8 | level(b + slopeB * far);
      const clear = alpha < opaque ? level(alpha) : -1, old = above[from];
      if (old && old.right === to && old.first === left && old.last === right && old.clear === clear) {
        old.bottom = row + 1;
        here[from] = old;
      } else if (parts.length === most) return null;
      else parts.push(here[from] = { left: from, right: to, top: row, bottom: row + 1, first: left, last: right, clear });
    }
    [above, here] = [here, above];
  }
  return parts.map(({ left, right, top, bottom, first, last, clear }) => {
    const rest = clear < 0 ? "" : hex[clear], color = colorOf(first) + rest;
    return { left, right, top, bottom, fill: first === last ? color : gp.linear(color, colorOf(last) + rest, 90) };
  });
}

function sketch(size, data, w, h) {
  for (let cell = 1; ; cell *= 2) {
    const columns = Math.ceil(w / cell), rows = Math.ceil(h / cell), cells = shrink(size, data, columns, rows);
    for (const slack of [1, 2, 4, 10]) {
      const parts = trace(cells, columns, rows, slack);
      if (parts) return { columns, rows, parts };
    }
  }
}

export function fitted({ width, height }, w, h) {
  const scale = Math.min(w / width, h / height);
  const [dw, dh] = [width, height].map(n => Math.max(1, Math.round(n * scale)));
  return { x: Math.floor((w - dw) / 2), y: Math.floor((h - dh) / 2), w: dw, h: dh };
}

const sketches = new WeakMap();

export function show({ draw }, image, left, top, width, height) {
  const { x, y, w, h } = fitted(image.texture, width, height), seen = sketches.has(image) || glance(image);
  if (!seen) return;
  if (!sketches.has(image)) sketches.set(image, sketch(seen, seen.data, w, h));
  const { columns, rows, parts } = sketches.get(image), dark = [];
  draw.rect(left + x, top + y, w, h, { fill: paper });
  for (let j = 0; j * check < h; j++) for (let i = j % 2; i * check < w; i += 2) {
    const [sx, sy] = [i * check, j * check], [sw, sh] = [Math.min(check, w - sx), Math.min(check, h - sy)];
    dark.push(`M${left + x + sx} ${top + y + sy}h${sw}v${sh}h${-sw}Z`);
  }
  draw.path(dark.join(""), { fill: squares });
  const across = n => left + x + n / columns * w, down = n => top + y + n / rows * h;
  for (const { left, right, top, bottom, fill } of parts)
    draw.rect(across(left), down(top), across(right) - across(left), down(bottom) - down(top), { fill });
}
