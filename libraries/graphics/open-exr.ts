import type { Vector2 } from "@gemma/core";
import { inflateSync } from "node:zlib";
import { lightFrom } from "./color-profile.ts";
import type { Room } from "./deep-png.ts";

interface Channel { readonly name: string; readonly type: number; readonly size: number; readonly start: number; readonly coarse: boolean }
type Part = Readonly<Record<string, Buffer>>;
type Shape = readonly [channels: readonly Channel[], width: number, rows: number];
interface Pixels { clipped: boolean; readonly words: Uint16Array; readonly values: Float16Array }
const damaged = "This picture is damaged", { ceil, max, min } = Math;
const packings = ["none", "RLE", "ZIPS", "ZIP", "PIZ", "PXR24", "B44", "B44A", "DWAA", "DWAB"], heights = [1, 1, 1, 16, 32, 16];
const sizes = [4, 2, 4], half = 1, whole = 0;

function headersOf(bytes: Buffer, view: DataView) {
  const flags = view.getUint32(4, true), parts: Part[] = [], many = !!(flags & 0x1000);
  let at = 8;
  const text = () => {
    const end = bytes.indexOf(0, at);
    if (end < 0) throw damaged;
    const found = bytes.toString("latin1", at, end);
    at = end + 1;
    return found;
  };
  do {
    const part: Record<string, Buffer> = {};
    for (let name; (name = text());) {
      text();
      const size = view.getInt32(at, true);
      if (size < 0 || at + size > bytes.length) throw damaged;
      part[name] = bytes.subarray(at + 4, at += 4 + size);
    }
    parts.push(part);
  } while (many && bytes[at]);
  return { parts, many, tiled: !!(flags & 0x200), deep: !!(flags & 0x800), at: many ? at + 1 : at };
}

const box = (bytes: Buffer) => Array.from({ length: 4 }, (_, i) => bytes.readInt32LE(4 * i)).map((n, i) => i > 1 ? n + 1 : n);

function channelsOf(list: Buffer) {
  const channels: Channel[] = [];
  for (let at = 0, start = 0; list[at];) {
    const end = list.indexOf(0, at), name = list.toString("latin1", at, end), type = list.readInt32LE(end + 1);
    if (type < 0 || type > 2) throw damaged;
    channels.push({ name, type, size: sizes[type], start, coarse: list.readInt32LE(end + 9) !== 1 || list.readInt32LE(end + 13) !== 1 });
    at = end + 17, start += sizes[type];
  }
  return channels;
}

function colorsOf(channels: readonly Channel[]) {
  const layers = Map.groupBy(channels, ({ name }) => name.slice(0, name.lastIndexOf(".") + 1)), tail = ({ name }: Channel) => name.slice(name.lastIndexOf(".") + 1).toUpperCase();
  const pick = (layer: readonly Channel[], names: readonly string[]) => names.map(name => layer.find(channel => tail(channel) === name));
  const ordered = [...layers].sort(([a], [b]) => Number(!!a) - Number(!!b)).map(([, layer]) => layer);
  for (const layer of ordered) {
    const [red, green, blue, alpha] = pick(layer, ["R", "G", "B", "A"]);
    if (red && green && blue) return { colors: [red, green, blue], alpha };
  }
  const [gray] = ordered.flatMap(layer => pick(layer, ["Y"])).filter(channel => channel !== undefined), one = gray ?? channels.find(channel => tail(channel) !== "A") ?? channels[0];
  return { colors: [one, one, one], alpha: ordered.find(layer => layer.includes(one))?.find(channel => channel !== one && tail(channel) === "A") };
}

function unzip(bytes: Buffer, size: number, inflated: Uint8Array = inflateSync(bytes)) {
  if (inflated.length !== size) throw damaged;
  const out = Buffer.allocUnsafe(size), middle = (size + 1) >> 1;
  for (let i = 0, low = 0, high = middle, sum = 128; i < size; i++) {
    sum = sum + inflated[i] - 128 & 255;
    if (i < middle) out[low] = sum, low += 2;
    else out[2 * (high++ - middle) + 1] = sum;
  }
  return out;
}

function runs(bytes: Buffer, size: number) {
  const out = new Uint8Array(size);
  let to = 0;
  for (let at = 0; at < bytes.length;) {
    const count = bytes.readInt8(at++), end = to + (count < 0 ? -count : count + 1);
    if (end > size) throw damaged;
    if (count < 0) out.set(bytes.subarray(at, at -= count), to);
    else out.fill(bytes[at++], to, end);
    to = end;
  }
  if (to !== size) throw damaged;
  return unzip(bytes, size, out);
}

function planes(bytes: Buffer, size: number, channels: readonly Channel[], width: number, rows: number) {
  const packed = inflateSync(bytes), out = Buffer.allocUnsafe(size);
  let at = 0, to = 0;
  for (let y = 0; y < rows; y++) for (const { type, size } of channels) {
    const count = type === 2 ? 3 : size, drop = size - count;
    for (let x = 0, sum = 0; x < width; x++) {
      let step = 0;
      for (let k = 0; k < count; k++) step = step << 8 | packed[at + k * width + x];
      sum = sum + (step << 8 * drop) | 0;
      for (let k = 0; k < size; k++) out[to++] = sum >>> 8 * k;
    }
    at += count * width;
  }
  if (at !== packed.length) throw damaged;
  return out;
}

const quick = 14;
function huffman(bytes: Buffer, count: number) {
  const first = bytes.readUInt32LE(0), last = bytes.readUInt32LE(4), lengths = new Uint8Array(65537), starts = new Uint32Array(60), counts = new Uint32Array(60);
  if (first > last || last > 65536) throw damaged;
  let at = 20, held = 0, bits = 0;
  const take = (n: number) => {
    while (bits < n) held = held << 8 | bytes[at++], bits += 8;
    bits -= n;
    return held >>> bits & (1 << n) - 1;
  };
  for (let i = first; i <= last;) {
    const length = take(6);
    if (length < 59) lengths[i++] = length;
    else i += length === 63 ? take(8) + 6 : length - 57;
  }
  for (const length of lengths) counts[length]++;
  for (let length = 58, code = 0; length > 0; length--) {
    starts[length] = code;
    code = code + counts[length] >>> 1;
  }
  const places = new Uint32Array(60), table = new Uint32Array(1 << quick), next = starts.slice();
  for (let length = 1, sum = 0; length < 59; length++) places[length] = sum, sum += counts[length];
  const symbols = new Uint32Array(65537);
  for (let i = first; i <= last; i++) {
    const length = lengths[i];
    if (!length) continue;
    const code = next[length]++;
    symbols[places[length] + code - starts[length]] = i;
    if (length <= quick) table.fill(i << 4 | length, code << quick - length, code + 1 << quick - length);
  }
  const out = new Uint16Array(count), end = bytes.length + 8;
  bits = held = 0;
  for (let to = 0; to < count;) {
    if (at > end) throw damaged;
    while (bits < 25) held = held << 8 | bytes[at++], bits += 8;
    const found = table[held >>> bits - quick & (1 << quick) - 1];
    let symbol = found >>> 4;
    if (found) bits -= found & 15;
    else {
      let code = take(quick), length = quick;
      do {
        if (++length > 58) throw damaged;
        code = 2 * code + take(1);
      } while (code < starts[length] || !counts[length]);
      symbol = symbols[places[length] + code - starts[length]];
    }
    if (symbol !== last) out[to++] = symbol;
    else {
      const times = take(8);
      if (!to || to + times > count) throw damaged;
      out.fill(out[to - 1], to, to += times);
    }
  }
  return out;
}

function unfold(data: Uint16Array, start: number, across: number, stepX: number, down: number, stepY: number, short: boolean) {
  let a = 0, b = 0;
  const split = short ? (low: number, high: number) => {
    const by = high << 16 >> 16;
    a = (low << 16 >> 16) + (by & 1) + (by >> 1);
    b = a - by;
  } : (low: number, high: number) => {
    b = low - (high >> 1) & 0xffff;
    a = high + b - 0x8000;
  };
  for (let step = 1 << 31 - Math.clz32(min(across, down)) >> 1; step; step >>= 1) {
    const x1 = step * stepX, y1 = step * stepY;
    let y = 0;
    for (; y + 2 * step <= down; y += 2 * step) {
      let at = start + y * stepY, x = 0;
      for (; x + 2 * step <= across; x += 2 * step, at += 2 * x1) {
        split(data[at], data[at + y1]);
        const upper = a & 0xffff, lower = b & 0xffff;
        split(data[at + x1], data[at + y1 + x1]);
        const upperRight = a & 0xffff, lowerRight = b & 0xffff;
        split(upper, upperRight);
        data[at] = a, data[at + x1] = b;
        split(lower, lowerRight);
        data[at + y1] = a, data[at + y1 + x1] = b;
      }
      if (across & step) {
        split(data[at], data[at + y1]);
        data[at] = a, data[at + y1] = b;
      }
    }
    if (down & step) for (let x = 0, at = start + y * stepY; x + 2 * step <= across; x += 2 * step, at += 2 * x1) {
      split(data[at], data[at + x1]);
      data[at] = a, data[at + x1] = b;
    }
  }
}

function wavelets(bytes: Buffer, size: number, channels: readonly Channel[], width: number, rows: number) {
  const low = bytes.readUInt16LE(0), high = bytes.readUInt16LE(2), known = max(0, high - low + 1), levels = new Uint16Array(65536);
  if (high > 8191) throw damaged;
  let most = 0;
  for (let i = 1; i < 65536; i++) {
    const at = (i >> 3) - low;
    if (at >= 0 && at < known && bytes[4 + at] >> (i & 7) & 1) levels[++most] = i;
  }
  const at = 4 + known, data = huffman(bytes.subarray(at + 4, at + 4 + bytes.readInt32LE(at)), size / 2), out = new Uint16Array(size / 2);
  const line = channels.reduce((sum, { size }) => sum + size / 2 * width, 0);
  let start = 0, column = 0;
  for (const { size } of channels) {
    const words = size / 2, long = words * width;
    for (let k = 0; k < words; k++) unfold(data, start + k, width, words, rows, long, most < 1 << 14);
    for (let y = 0; y < rows; y++) for (let x = 0, from = start + y * long, to = y * line + column; x < long; x++) out[to + x] = levels[data[from + x]];
    start += long * rows, column += long;
  }
  return Buffer.from(out.buffer);
}

function unpack(kind: number, bytes: Buffer, size: number, ...shape: Shape) {
  if (bytes.length >= size || !kind) {
    if (bytes.length < size) throw damaged;
    return bytes;
  }
  return kind === 1 ? runs(bytes, size) : kind < 4 ? unzip(bytes, size) : kind === 4 ? wavelets(bytes, size, ...shape) : planes(bytes, size, ...shape);
}

function place(out: Pixels, k: number, lines: number, view: DataView, { type, size }: Channel, start: number, stride: number, [left, right]: Vector2, tops: (line: number) => number) {
  for (let y = 0; y < lines; y++) {
    const row = tops(y);
    if (row < 0) continue;
    let at = start + y * stride + size * left, to = row + k;
    if (type === half) for (let x = left; x < right; x++, at += 2, to += 4) out.words[to] = view.getUint16(at, true);
    else for (let x = left; x < right; x++, at += 4, to += 4) {
      const value = type === whole ? view.getUint32(at, true) : view.getFloat32(at, true);
      if (k < 3 && Math.abs(value) > 65504) out.clipped = true;
      out.values[to] = value;
    }
  }
}

function settle(out: Pixels, { alpha, matrix }: { readonly alpha: Channel | undefined; readonly matrix: ReturnType<typeof lightFrom> }) {
  const { words, values } = out;
  for (let i = 0; i < words.length; i += 4) {
    for (let k = i; k < i + 4; k++) if ((words[k] & 0x7c00) === 0x7c00) {
      if (k < i + 3 && !(words[k] & 0x3ff)) out.clipped = true;
      words[k] = words[k] & 0x3ff ? 0 : words[k] & 0x8000 | 0x7bff;
    }
    if (matrix) {
      const r = values[i], g = values[i + 1], b = values[i + 2];
      for (let k = 0; k < 3; k++) {
        const value = matrix[k][0] * r + matrix[k][1] * g + matrix[k][2] * b;
        if (Math.abs(value) > 65504) out.clipped = true;
        values[i + k] = max(-65504, min(65504, value));
      }
    }
    if (alpha) values[i + 3] = max(0, min(1, values[i + 3]));
  }
}

function pointsOf(list: Buffer) {
  const point = (i: number): Vector2 => [list.readFloatLE(8 * i), list.readFloatLE(8 * i + 4)];
  return [point(0), point(1), point(2), point(3)] as const;
}

export function readExr(bytes: Buffer, roomFor: Room) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), { parts, many, tiled, deep, at } = headersOf(bytes, view);
  const typeOf = (part: Part) => part.type?.toString("latin1") ?? "", flat = parts.map(part => !deep && !typeOf(part).startsWith("deep"));
  if (!flat.some(Boolean)) throw "This EXR holds deep pixels, which Gemma cannot read";
  const lists = parts.map((part, i) => flat[i] ? channelsOf(part.channels) : []), colored = lists.findIndex(list => list.length && new Set(colorsOf(list).colors).size > 1);
  const which = colored < 0 ? flat.indexOf(true) : colored, part = parts[which], channels = lists[which], kind = part.compression[0];
  if (!channels.length) throw "This EXR holds no picture";
  if (kind > 5) throw `Gemma reads an EXR packed with ZIP or PIZ, not with ${packings[kind] ?? "this newer way"}`;
  if (channels.some(channel => channel.coarse)) throw "This EXR keeps some colors at a lower resolution, which Gemma cannot read";
  const { colors, alpha } = colorsOf(channels), [x0, y0, x1, y1] = box(part.dataWindow), [left, top, right, bottom] = box(part.displayWindow);
  const width = right - left, height = bottom - top;
  roomFor(width, height);
  roomFor(x1 - x0, y1 - y0);

  const inTiles = many ? typeOf(part) === "tiledimage" : tiled, tile = inTiles ? [part.tiles.readUInt32LE(0), part.tiles.readUInt32LE(4)] : [x1 - x0, heights[kind]];
  if (!tile.every(n => n > 0)) throw damaged;
  const across = ceil((x1 - x0) / tile[0]), down = ceil((y1 - y0) / tile[1]), before = parts.slice(0, which).reduce((sum, part) => sum + part.chunkCount.readInt32LE(0), 0);
  const words = new Uint16Array(4 * width * height), out = { words, values: new Float16Array(words.buffer), clipped: false }, one = channels.reduce((sum, { size }) => sum + size, 0);
  for (let i = 0; i < across * down; i++) {
    let from = Number(view.getBigUint64(at + 8 * (before + i), true));
    if (!from) throw damaged;
    if (many) from += 4;
    const x = x0 + (inTiles ? view.getInt32(from, true) * tile[0] : 0), y = inTiles ? y0 + view.getInt32(from + 4, true) * tile[1] : view.getInt32(from, true);
    if (x < x0 || x >= x1 || y < y0 || y >= y1) throw damaged;
    from += inTiles ? 16 : 4;
    const wide = min(tile[0], x1 - x), lines = min(tile[1], y1 - y), size = view.getInt32(from, true);
    if (size < 0 || from + 4 + size > bytes.length) throw damaged;
    const block = unpack(kind, bytes.subarray(from + 4, from + 4 + size), one * wide * lines, channels, wide, lines), pixels = new DataView(block.buffer, block.byteOffset, block.byteLength);
    const edges: Vector2 = [max(0, left - x), min(wide, right - x)], tops = (line: number) => y + line < top || y + line >= bottom ? -1 : 4 * ((y + line - top) * width + x + edges[0] - left);
    [...colors, alpha].forEach((channel, k) => {
      if (channel) place(out, k, lines, pixels, channel, channel.start * wide, one * wide, edges, tops);
      else for (let line = 0; line < lines; line++) for (let to = tops(line) + 3, n = edges[0]; to > 2 && n < edges[1]; n++, to += 4) words[to] = 0x3c00;
    });
  }
  const given = part.chromaticities;
  settle(out, { alpha, matrix: given ? lightFrom(pointsOf(given)) : null });
  return { width, height, data: words, clipped: out.clipped };
}
