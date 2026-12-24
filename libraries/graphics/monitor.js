import { glance, gp, instruments, mediaError, readBuffer, ui } from "@gemma/core";
import { centered, coverage, level } from "./pixels.js";

const checks = [[233, 235, 235], [150, 159, 162]], check = 8;
const cell = 2, budget = 1200;
const edge = 5, feed = { width: 92, height: 60 };
const hex = Array.from({ length: 256 }, (_, n) => n.toString(16).padStart(2, "0"));
const round = n => Math.round(n * 100) / 100;

export const pixels = image => ({ ...image.texture, data: readBuffer(image) });

function fit({ width, height }, w, h) {
  const scale = Math.min(w / width, h / height), dw = Math.max(1, width * scale), dh = Math.max(1, height * scale);
  const count = (size, room) => {
    const most = Math.max(1, Math.round(room / cell));
    return size < most ? size * Math.floor(most / size) : most;
  };
  return { x: (w - dw) / 2, y: (h - dh) / 2, w: dw, h: dh, columns: count(width, dw), rows: count(height, dh) };
}

function spots(count, size) {
  const n = Math.min(4, Math.ceil(size / count)), step = size / (count * n);
  return { n, at: Int32Array.from({ length: count * n }, (_, i) => Math.floor((i + 0.5) * step)) };
}

function shrink({ width, height, format, data }, columns, rows) {
  const across = spots(columns, width), down = spots(rows, height), out = new Float32Array(4 * columns * rows);
  const gray = format === "r8", share = 1 / (across.n * down.n);
  for (let y = 0; y < down.at.length; y++) {
    const from = 4 * columns * Math.floor(y / down.n), line = down.at[y] * width;
    for (let x = 0; x < across.at.length; x++) {
      const to = from + 4 * Math.floor(x / across.n), pixel = line + across.at[x];
      if (gray) {
        for (let c = 0; c < 3; c++) out[to + c] += data[pixel] * share;
        out[to + 3] += share;
        continue;
      }
      const alpha = data[4 * pixel + 3] / 255 * share;
      for (let c = 0; c < 3; c++) out[to + c] += data[4 * pixel + c] * alpha;
      out[to + 3] += alpha;
    }
  }
  return out;
}

function trace(colors, columns, rows, slack) {
  const steepest = 8 * slack;
  const parts = [], start = [0, 0, 0], low = [0, 0, 0], high = [0, 0, 0];
  const code = (slope, at) => "#" + start.map((c, i) => hex[Math.max(0, Math.min(255, Math.round(c + slope[i] * at)))]).join("");
  let above = new Map();
  for (let y = 0; y < rows; y++) {
    const here = new Map(), row = 3 * y * columns;
    for (let from = 0, to; from < columns; from = to) {
      for (let c = 0; c < 3; c++) {
        start[c] = colors[row + 3 * from + c];
        low[c] = -steepest;
        high[c] = steepest;
      }
      for (to = from + 1; to < columns; to++) {
        const run = to - from, l = low.slice(), h = high.slice();
        let open = true;
        for (let c = 0; c < 3; c++) {
          const rise = colors[row + 3 * to + c] - start[c];
          l[c] = Math.max(l[c], (rise - slack) / run);
          h[c] = Math.min(h[c], (rise + slack) / run);
          open &&= l[c] <= h[c];
        }
        if (!open) break;
        for (let c = 0; c < 3; c++) { low[c] = l[c]; high[c] = h[c]; }
      }
      const slope = low.map((l, c) => to - from === 1 || l <= 0 && high[c] >= 0 ? 0 : (l + high[c]) / 2);
      const left = code(slope, -0.5), right = code(slope, to - from - 0.5), key = from + " " + to + left + right;
      let part = above.get(key);
      if (part) part.bottom = y + 1;
      else parts.push(part = { left: from, right: to, top: y, bottom: y + 1, fill: left === right ? left : gp.linear(left, right, 90) });
      here.set(key, part);
    }
    above = here;
  }
  return parts;
}

function drawing(picture, size, w, h) {
  const { x, y, w: dw, h: dh, columns, rows } = fit(size, w, h);
  const cells = shrink(picture, columns, rows), colors = new Float32Array(3 * columns * rows);
  for (let r = 0, i = 0; r < rows; r++) {
    const down = Math.floor((r + 0.5) * dh / rows / check);
    for (let q = 0; q < columns; q++, i++) {
      const back = checks[down + Math.floor((q + 0.5) * dw / columns / check) & 1], rest = 1 - cells[4 * i + 3];
      for (let c = 0; c < 3; c++) colors[3 * i + c] = cells[4 * i + c] + back[c] * rest;
    }
  }
  let parts;
  for (let slack = 3; slack < 256; slack *= 2) {
    parts = trace(colors, columns, rows, slack);
    if (parts.length <= budget) break;
  }
  const across = q => round(x + dw * q / columns), down = r => round(y + dh * r / rows);
  return parts.map(({ left, right, top, bottom, fill }) => [
    across(left), down(top), round(across(right) - across(left)), round(down(bottom) - down(top)), { fill },
  ]);
}

const drawn = new WeakMap();
function sketch(image, w, h) {
  const sizes = drawn.get(image) ?? new Map(), key = w + " " + h;
  drawn.set(image, sizes);
  if (!sizes.has(key)) {
    const seen = glance(image);
    if (!seen) return [];
    sizes.set(key, drawing(seen, image.texture, w, h));
  }
  return sizes.get(key);
}

const red = "#ff9386", most = 4, leading = 16;
function gist(fault, letters) {
  const found = /\berror: ([^\n]+)/.exec(fault)?.[1] ?? fault.split("\n")[0].replace(/^((\w*Error|texture|WGSL): )+/, "");
  const lines = [""];
  for (const word of found.split(/\s+/)) {
    const line = lines.at(-1);
    if (line && line.length + word.length >= letters) lines.push(word);
    else lines[lines.length - 1] = line ? line + " " + word : word;
  }
  return lines.length > most ? [...lines.slice(0, most - 1), lines[most - 1] + " …"] : lines;
}

function seen({ picture, view, ...source }) {
  const fault = picture && mediaError(picture);
  return fault ? { ...source, fault } : { ...source, picture: picture && view ? view(picture) : picture };
}

function screen(p, y, height, { picture, fault, connected = true }, foot = 0) {
  const w = p.width - 2 * edge, h = height - 2 * edge - foot;
  p.well(0, y, p.width, height);
  if (fault) {
    const lines = w < 100 ? ["Failed"] : gist(fault, Math.floor(w / 6.5)), top = y + edge + (h - leading * lines.length) / 2 + 12;
    lines.forEach((line, i) => p.text(p.width / 2, top + leading * i, line, red, 12.5, "middle", w - 4));
  } else if (picture) {
    const parts = picture.texture ? sketch(picture, w, h) : drawing(picture, picture, w, h);
    for (const [left, top, width, high, options] of parts) p.draw.rect(edge + left, y + edge + top, width, high, options);
  } else if (connected) {
    const middle = p.width / 2, line = y + edge + h / 2;
    p.line(middle - 7, line, middle + 7, line, instruments.low, 2);
  }
}

export function levels(cutter, frame, settings) {
  const mask = glance(cutter), size = cutter.texture;
  if (!mask) return null;
  const { columns, rows } = fit(frame, feed.width - 2 * edge, feed.height - 2 * edge);
  const across = spots(columns, frame.width), down = spots(rows, frame.height);
  const left = centered(frame.width, size.width), top = centered(frame.height, size.height);
  const near = (n, full, small) => Math.floor((n + 0.5) * small / full);
  const luminance = settings.channel === "Luminance", sums = new Float32Array(columns * rows);
  for (let i = 0; i < down.at.length; i++) {
    const y = down.at[i] - top, from = columns * Math.floor(i / down.n);
    if (y < 0 || y >= size.height) continue;
    const row = near(y, size.height, mask.height) * mask.width;
    for (let j = 0; j < across.at.length; j++) {
      const x = across.at[j] - left;
      if (x >= 0 && x < size.width) sums[from + Math.floor(j / across.n)] += level(mask, row + near(x, size.width, mask.width), luminance);
    }
  }
  const shown = { width: columns, height: rows, format: "r8" };
  const small = { ...shown, data: Uint8Array.from(sums, sum => sum / (across.n * down.n) + 0.5) };
  return { ...shown, data: coverage(small, shown, { ...settings, feather: settings.feather * columns / frame.width }) };
}

const gap = 7, foot = 14, height = 2 * feed.height + gap;

export function monitors(context, sources) {
  const feeds = Object.entries(sources).map(([key, source]) => {
    const shown = seen(source);
    return ui.ports(ui.fixed(feed.width, feed.height, instruments.face(feed.width, feed.height, p =>
      screen(p, 0, feed.height, shown))), { input: key });
  });
  const picture = context.output("image"), shown = seen({ picture }), width = 211;
  const result = ui.fixed(width, height, instruments.face(width, height, p => {
    screen(p, 0, height, shown, foot);
    if (picture) p.text(width / 2, height - 7, picture.texture.width + " × " + picture.texture.height, instruments.low, 11);
  }));
  return ui.row([ui.column(feeds, { gap }), ui.ports(result, { output: "image" })]);
}
