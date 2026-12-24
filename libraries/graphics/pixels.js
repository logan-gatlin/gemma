export const centered = (frame, size) => Math.trunc((frame - size) / 2);

function overlap(frame, picture) {
  const left = centered(frame.width, picture.width), top = centered(frame.height, picture.height);
  return {
    left, top,
    x0: Math.max(0, left), x1: Math.min(frame.width, left + picture.width),
    y0: Math.max(0, top), y1: Math.min(frame.height, top + picture.height),
  };
}

export const modes = ["Over", "Add", "Multiply"];

export function layer(frame, front, mode, opacity) {
  if (!(opacity > 0)) return;
  const { left, top, x0, x1, y0, y1 } = overlap(frame, front);
  const out = frame.data, src = front.data, strength = Math.min(1, opacity) / 255;
  const add = mode === "Add", multiply = mode === "Multiply", over = !add && !multiply;
  for (let y = y0; y < y1; y++) {
    let i = 4 * (y * frame.width + x0), j = 4 * ((y - top) * front.width + x0 - left);
    for (const end = i + 4 * (x1 - x0); i < end; i += 4, j += 4) {
      const f = src[j + 3] * strength;
      if (f === 0) continue;
      if (over && f === 1) {
        out[i] = src[j];
        out[i + 1] = src[j + 1];
        out[i + 2] = src[j + 2];
        out[i + 3] = 255;
        continue;
      }
      const b = out[i + 3] / 255, alpha = add ? Math.min(1, f + b) : f + b - f * b;
      const level = (255 * alpha + 0.5) | 0;
      if (level === 0) {
        out[i] = out[i + 1] = out[i + 2] = out[i + 3] = 0;
        continue;
      }
      const behind = add ? b : b * (1 - f), meet = multiply ? f * b / 255 : 0, alone = multiply ? f * (1 - b) : f;
      for (let c = 0; c < 3; c++) {
        const s = src[j + c], d = out[i + c];
        const sum = s * alone + d * behind + s * d * meet;
        out[i + c] = ((add && sum > 255 ? 255 : sum) / alpha + 0.5) | 0;
      }
      out[i + 3] = level;
    }
  }
}

export const channels = ["Alpha", "Luminance"];

export function level({ data, format }, i, luminance) {
  if (format === "r8") return data[i];
  const at = 4 * i, alpha = data[at + 3];
  if (!luminance) return alpha;
  return ((2126 * data[at] + 7152 * data[at + 1] + 722 * data[at + 2]) * alpha / 2550000 + 0.5) | 0;
}

const FINE = 2 ** 20;

function before(sums, n, x) {
  return x < 0 ? x * sums[1] : x > n ? sums[n] + (x - n) * (sums[n] - sums[n - 1]) : sums[x];
}

function box(line, sums, n, radius) {
  const k = Math.floor(radius), wide = (radius - k) / (2 * radius + 1), narrow = (1 - radius + k) / (2 * radius + 1);
  for (let x = 0, sum = 0; x < n; x++) sums[x + 1] = sum += line[x];
  const from = Math.min(n, k + 1), to = Math.max(from, n - k - 1);
  for (let x = 0; x < n; x = x + 1 === from ? to : x + 1) {
    line[x] = Math.floor(narrow * (before(sums, n, x + k + 1) - before(sums, n, x - k))
      + wide * (before(sums, n, x + k + 2) - before(sums, n, x - k - 1)) + 0.5);
  }
  for (let x = from, lo = from - k, hi = from + k + 1; x < to; x++, lo++, hi++)
    line[x] = Math.floor(narrow * (sums[hi] - sums[lo]) + wide * (sums[hi + 1] - sums[lo - 1]) + 0.5);
}

function soften(field, width, radius) {
  const reach = 3 * Math.ceil(radius), sums = new Float64Array(width + 1), line = new Float64Array(width);
  const blur = (row, first, last) => {
    const from = Math.max(0, first - reach), n = Math.min(width, last + reach + 1) - from;
    for (let x = 0; x < n; x++) line[x] = field[row + from + x];
    for (let pass = 0; pass < 3; pass++) box(line, sums, n, radius);
    for (let x = 0; x < n; x++) field[row + from + x] = line[x];
  };
  for (let row = 0; row < field.length; row += width) {
    let first = -1, last = -1;
    for (let x = 1; x < width; x++) {
      if (field[row + x] === field[row + x - 1]) continue;
      if (first >= 0 && x - 1 - last > 2 * reach) {
        blur(row, first, last);
        first = -1;
      }
      if (first < 0) first = x - 1;
      last = x;
    }
    if (first >= 0) blur(row, first, last);
  }
}

function turned(field, width, height) {
  const out = new Int32Array(field.length), tile = 32;
  for (let top = 0; top < height; top += tile) {
    for (let left = 0; left < width; left += tile) {
      const x1 = Math.min(width, left + tile), y1 = Math.min(height, top + tile);
      for (let y = top; y < y1; y++)
        for (let x = left, i = y * width + x, j = x * height + y; x < x1; x++, i++, j += height) out[j] = field[i];
    }
  }
  return out;
}

function inked(mask, luminance, left, right, top, bottom) {
  let x0 = right, x1 = left, y0 = bottom, y1 = top;
  for (let y = top; y < bottom; y++) {
    const row = y * mask.width;
    let from = left, to = right;
    while (from < right && !level(mask, row + from, luminance)) from++;
    if (from >= right) continue;
    while (to > x1 && !level(mask, row + to - 1, luminance)) to--;
    x0 = Math.min(x0, from), x1 = Math.max(x1, to);
    y0 = Math.min(y0, y), y1 = y + 1;
  }
  return y1 > y0 ? { x0, x1, y0, y1 } : null;
}

export function coverage(mask, frame, { channel, invert, feather }) {
  const { width, height } = frame, luminance = channel === "Luminance", flip = invert ? 255 : 0;
  const { left, top, x0, x1, y0, y1 } = overlap(frame, mask);
  const out = new Uint8Array(width * height), radius = Math.min(1e5, Math.max(0, feather) / 6);
  if (!radius) {
    if (flip) out.fill(flip);
    for (let y = y0; y < y1; y++) {
      let i = y * width + x0, j = (y - top) * mask.width + x0 - left;
      for (let x = x0; x < x1; x++, i++, j++) out[i] = level(mask, j, luminance) ^ flip;
    }
    return out;
  }
  const reach = 3 * Math.ceil(radius), right = left + mask.width, bottom = top + mask.height;
  let l = Math.max(-reach, Math.min(0, left)), r = Math.min(width + reach, Math.max(width, right));
  let t = Math.max(-reach, Math.min(0, top)), b = Math.min(height + reach, Math.max(height, bottom));
  const ink = inked(mask, luminance, Math.max(l, left) - left, Math.min(r, right) - left, Math.max(t, top) - top, Math.min(b, bottom) - top);
  if (flip) out.fill(flip);
  if (!ink) return out;
  l = Math.max(l, left + ink.x0 - reach - 1), r = Math.min(r, left + ink.x1 + reach + 1);
  t = Math.max(t, top + ink.y0 - reach - 1), b = Math.min(b, top + ink.y1 + reach + 1);
  const w = r - l, h = b - t, from = left + ink.x0, to = left + ink.x1;
  let field = new Int32Array(w * h);
  for (let y = top + ink.y0; y < top + ink.y1; y++) {
    let i = (y - t) * w + from - l, j = (y - top) * mask.width + ink.x0;
    for (let x = from; x < to; x++, i++, j++) field[i] = FINE * level(mask, j, luminance);
  }
  soften(field, w, radius);
  field = turned(field, w, h);
  soften(field, h, radius);
  field = turned(field, h, w);
  const start = Math.max(0, l), end = Math.min(width, r);
  for (let y = Math.max(0, t); y < Math.min(height, b); y++)
    for (let x = start, i = y * width + x, j = (y - t) * w + x - l; x < end; x++, i++, j++) out[i] = ((field[j] + FINE / 2) >> 20) ^ flip;
  return out;
}

export function cut({ data }, levels) {
  for (let i = 0, at = 0; i < levels.length; i++, at += 4) {
    if (!levels[i]) { data[at] = data[at + 1] = data[at + 2] = data[at + 3] = 0; continue; }
    if (levels[i] === 255 && data[at + 3]) continue;
    const alpha = (data[at + 3] * levels[i] / 255 + 0.5) | 0;
    if (alpha === 0) data[at] = data[at + 1] = data[at + 2] = 0;
    data[at + 3] = alpha;
  }
}
