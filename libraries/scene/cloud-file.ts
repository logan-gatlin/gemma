import { extname } from "node:path";
import type { Vector3 } from "@gemma/core";
import { clamp, fileFault, light } from "@gemma/core/internal.ts";
import { stat, readFile } from "node:fs/promises";
import { totalmem } from "node:os";
import { unpack } from "./packed-ply.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { anglesOf, axesOf } from "./places.ts";
import { brimOf, damaged, openPly, seatOf, tints, veils, viewOf, wholeOf, type Element, type Field } from "./ply.ts";

type Column = Float64Array;
type Turn = readonly [axis: 0 | 1 | 2, sign: 1 | -1];
interface Found { readonly total: number; readonly place: readonly Column[]; readonly paint?: readonly Column[] | null; readonly whole?: number; readonly opacity?: Column | null; readonly up?: readonly Turn[] }
export interface Cloud { readonly splat?: Column; readonly rotation?: Column; readonly total: number; readonly count: number; readonly half: Vector3; readonly position: Column; readonly color: Column | null; readonly opacity: Column | null }
const { ceil, exp, floor, hypot, max, min, PI, sqrt } = Math;
const most = 4_000_000, long = 1000, none = "This file holds no points", packed = "This file is packed. Save it as .las to open it";
const upright: readonly Turn[] = [[0, 1], [1, 1], [2, 1]], risen: readonly Turn[] = [[0, 1], [2, 1], [1, -1]], tipped: readonly Turn[] = [[0, 1], [1, -1], [2, -1]];
const kept = (total: number) => min(total, most), pick = (i: number, total: number) => total > most ? floor(i * total / most) : i;
const cut = (count: number, promised: number) => `This file ends after ${count.toLocaleString("en")} of its ${promised.toLocaleString("en")} points`;

function strided(view: DataView, from: number, stride: number, total: number, little: boolean) {
  const count = max(0, floor((view.byteLength - from) / stride));
  if (count < total) throw cut(count, total);
  return ([read, size]: Field["kind"], offset: number) => {
    const column = new Float64Array(kept(total));
    if (offset + size > stride) throw damaged;
    for (let i = 0; i < column.length; i++) column[i] = view[read](from + offset + stride * pick(i, total), little);
    return column;
  };
}

const tens = Array.from({ length: 16 }, (_, i) => 10 ** i), isBlank = (c: number) => c <= 32 || c === 44 || c === 59, isDigit = (c: number) => c >= 48 && c <= 57;
function scanner(bytes: Uint8Array, at = 0) {
  const { length } = bytes;
  const pass = () => {
    const end = bytes.indexOf(10, at);
    at = end < 0 ? length : end + 1;
  };
  function more() {
    while (at < length && bytes[at] !== 10 && isBlank(bytes[at])) at++;
    return at < length && bytes[at] !== 10;
  }
  function row() {
    for (; at < length; pass()) {
      if (!more()) continue;
      const c = bytes[at];
      if (isDigit(c) || c === 43 || c === 45 || c === 46 || (c | 32) === 110 && (bytes[at + 1] | 32) === 97) return true;
    }
    return false;
  }
  function number() {
    const from = at, sign = bytes[at] === 45 ? -1 : 1;
    let whole = 0, digits = 0, places = 0;
    if (sign < 0 || bytes[at] === 43) at++;
    for (; at < length && isDigit(bytes[at]); at++, digits++) whole = 10 * whole + bytes[at] - 48;
    if (bytes[at] === 46) for (at++; at < length && isDigit(bytes[at]); at++, digits++, places++) whole = 10 * whole + bytes[at] - 48;
    if (digits && digits < 16 && (at === length || isBlank(bytes[at]))) return sign * whole / tens[places];
    while (at < length && !isBlank(bytes[at])) at++;
    return Number(String.fromCharCode(...bytes.subarray(from, min(at, from + 64))));
  }
  function numbers() {
    const list: number[] = [];
    while (more()) list.push(number());
    pass();
    return list;
  }
  return { get at() { return at; }, pass, more, row, number, numbers };
}

function lined(bytes: Uint8Array, from: number, total: number, wanted: readonly number[]) {
  const scan = scanner(bytes, from), last = max(...wanted), columns = wanted.map(() => new Float64Array(kept(total)).fill(NaN));
  const seats = Array.from({ length: last + 1 }, (_, k) => wanted.flatMap((name, i) => name === k ? [columns[i]] : []));
  let count = 0, whole = 0;
  for (let n = 0; count < kept(total) && scan.row(); n++) {
    if (n === pick(count, total)) {
      let k = 0;
      for (; k <= last && scan.more(); k++) {
        const value = scan.number();
        for (const column of seats[k]) column[count] = value;
      }
      count++;
      if (k > last) whole++;
    }
    scan.pass();
  }
  return { columns, count, whole };
}

function pastElement(view: DataView, little: boolean, at: number, { count, fields }: Element) {
  if (!fields.some(({ size }) => size)) return at + count * fields.reduce((sum, { kind }) => sum + kind[1], 0);
  for (let i = 0; i < count; i++) for (const { size, kind: [, wide] } of fields) at += size ? size[1] + view[size[0]](at, little) * wide : wide;
  return at;
}

function readPly(bytes: Uint8Array): Found {
  const { elements, from, written, little } = openPly(bytes), seat = elements.findIndex(({ name }) => name === "vertex"), before = elements.slice(0, seat);
  if (seat < 0 || !elements[seat].count) throw none;
  const { count: total, fields } = elements[seat], view = viewOf(bytes);
  const indexOf = (...names: readonly string[]) => seatOf(fields, names);
  const place = [indexOf("x"), indexOf("y"), indexOf("z")], waves = [0, 1, 2].map(i => indexOf("f_dc_" + i)), splat = !waves.includes(-1);
  const paint = splat ? waves : tints.map(names => seatOf(fields, names)), veil = splat ? indexOf("opacity") : seatOf(fields, veils);
  if (place.includes(-1) || fields.some(({ size }) => size)) throw damaged;
  const wanted = [...place, ...paint.includes(-1) ? [] : paint, ...veil < 0 ? [] : [veil]];
  let columns: readonly Column[];
  if (written) {
    const scan = scanner(bytes, from);
    for (let n = before.reduce((sum, { count }) => sum + count, 0); n > 0 && scan.row(); n--) scan.pass();
    const read = lined(bytes, scan.at, total, wanted);
    if (read.whole < kept(total)) throw cut(pick(read.whole, total), total);
    ({ columns } = read);
  } else {
    const start = before.reduce((at, element) => pastElement(view, little, at, element), from), offsets: number[] = [];
    let stride = 0;
    for (const { kind } of fields) offsets.push(stride), stride += kind[1];
    const column = strided(view, start, stride, total, little);
    columns = wanted.map(i => column(fields[i].kind, offsets[i]));
  }
  const spots = columns.slice(0, 3), paints = paint.includes(-1) ? null : columns.slice(3, 6), opacity = veil < 0 ? null : columns[paint.includes(-1) ? 3 : 6];
  if (splat) return { total, place: spots, paint: paints?.map(column => column.map(n => 0.5 + 0.282 * n)), whole: 1, opacity: opacity?.map(n => 1 / (1 + exp(-n))), up: tipped };
  const clear = opacity ? brimOf(fields[veil], [opacity]) : 1;
  return { total, place: spots, paint: paints, whole: paints ? brimOf(fields[paint[0]], paints) : 1, opacity: opacity?.map(n => n / clear) };
}

function readText(bytes: Uint8Array): Found {
  const scan = scanner(bytes), first = scan.row() ? scan.numbers() : [], promised = first.length === 1 ? first[0] : 0, from = promised ? scan.at : 0;
  const rows = scanner(bytes, from), { length: wide } = rows.row() ? rows.numbers() : first;
  if (wide < 3) throw none;
  let total = 1;
  for (; rows.row(); rows.pass()) total++;
  const start = wide === 7 || wide === 10 ? 4 : 3, sets = [start, start + 3].filter(at => at + 3 <= wide);
  const { columns, whole } = lined(bytes, from, total, [0, 1, 2, ...sets.flatMap(at => [at, at + 1, at + 2])]), there = total <= most ? whole : total;
  if (there < promised) throw cut(there, promised);
  const paints = sets.map((_, i) => columns.slice(3 * i + 3, 3 * i + 6)).filter(set => set.every(column => column.every(n => !(n < 0))));
  const paint = paints.sort((a, b) => wholeOf(b) - wholeOf(a))[0];
  return { total, place: columns.slice(0, 3), paint, up: risen };
}

const paintAt: Readonly<Partial<Record<number, number>>> = { 2: 20, 3: 28, 5: 28, 7: 30, 8: 30, 10: 30 };
function readLas(bytes: Uint8Array): Found {
  if (bytes.length < 227 || String.fromCharCode(...bytes.subarray(0, 4)) !== "LASF") throw damaged;
  const view = viewOf(bytes), form = view.getUint8(104), stride = view.getUint16(105, true), minor = view.getUint8(25);
  if (form & 0xc0) throw packed;
  const total = minor > 3 && bytes.length >= 255 ? Number(view.getBigUint64(247, true)) : view.getUint32(107, true);
  if (!total) throw none;
  if (stride < 12) throw damaged;
  const column = strided(view, view.getUint32(96, true), stride, total, true), at = paintAt[form];
  const place = three(k => {
    const scale = view.getFloat64(131 + 8 * k, true), offset = view.getFloat64(155 + 8 * k, true);
    return column(["getInt32", 4], 4 * k).map(n => n * scale + offset);
  });
  const paint = at === undefined ? null : three(k => column(["getUint16", 2], at + 2 * k));
  return { total, place, paint, whole: paint ? max(255, wholeOf(paint)) : 255, up: risen };
}

function boxOf(place: readonly Column[], stride = 1) {
  const spans = place.map(column => {
    let low = Infinity, high = -Infinity;
    for (let i = 0; i < column.length; i += stride) low = min(low, column[i]), high = max(high, column[i]);
    return [low, high];
  });
  const step = max(stride, floor(place[0].length / stride / 50_000) * stride), size = (spans: readonly (readonly number[])[]) => max(...spans.map(([low, high]) => high - low));
  const inner = place.map(column => {
    const some = Float64Array.from({ length: floor(ceil(column.length / stride) * stride / step) }, (_, i) => column[i * step]).sort(), rim = floor(some.length / 100);
    return [some[rim], some[some.length - 1 - rim]];
  });
  return size(inner) > 0 && size(spans) > 4 * size(inner) ? inner : spans;
}

function settle({ total, place: raw, paint, whole = paint ? wholeOf(paint) : 1, opacity: veil, up = upright }: Found): Cloud {
  const good = raw[0].map((_, i) => Number(raw.every(column => Number.isFinite(column[i])))), count = good.reduce((sum, n) => sum + n, 0);
  if (!count) throw none;
  const only = (column: Column) => count < column.length ? column.filter((_, i) => good[i]) : column;
  const place = raw.map(only), box = boxOf(place), side = max(...box.map(([low, high]) => high - low)), scale = side > 0 ? long / side : 1;
  const position = new Float64Array(3 * count);
  up.forEach(([axis, sign], k) => {
    const column = place[axis], middle = (box[axis][0] + box[axis][1]) / 2;
    for (let i = 0; i < count; i++) position[3 * i + k] = (column[i] - middle) * scale * sign;
  });
  const color = paint ? new Float64Array(4 * count).fill(1) : null;
  if (color) paint?.map(only).forEach((column, k) => {
    for (let i = 0; i < count; i++) color[4 * i + k] = clamp(column[i] / whole || 0);
  });
  const opacity = veil && only(veil).map(n => clamp(n));
  return { total: total - raw[0].length + count, count, half: three(k => (box[up[k][0]][1] - box[up[k][0]][0]) / 2 * scale), position, color, opacity: opacity?.some(n => n < 1) ? opacity : null };
}

const readers: Readonly<Partial<Record<string, (bytes: Uint8Array) => Found>>> = { ".ply": readPly, ".xyz": readText, ".pts": readText, ".las": readLas, ".laz": () => { throw packed; } };
const names = ["x", "y", "z", "f_dc_0", "f_dc_1", "f_dc_2", "opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"];
type RecordAt = (row: Float64Array, view: DataView, at: number, index: number) => void;
type Slice = (at: number, length: number) => Promise<Uint8Array>;
const splatRecord: RecordAt = (row, view, at) => {
  for (let k = 0; k < 3; k++) {
    row[k] = view.getFloat32(at + 4 * k, true);
    row[k + 7] = view.getFloat32(at + 12 + 4 * k, true);
  }
  for (let k = 0; k < 4; k++) {
    row[k + 3] = view.getUint8(at + 24 + k) / 255;
    row[k + 10] = view.getUint8(at + 28 + k) - 128;
  }
};

function roomFor(bytes: number) {
  const limit = min(1024, floor(totalmem() / (4 * 2 ** 20)));
  if (bytes > limit * 2 ** 20) throw `This scan exceeds the ${limit} MB limit for loading points`;
}

async function gaussian(slice: Slice, size: number, header?: ReturnType<typeof openPly>): Promise<Cloud | null> {
  let total = size / 32, stride = 32, from = 0, decode = splatRecord, linear = false, packed = false;
  if (!header && (!size || size % stride)) throw "A SPLAT file needs one complete 32-byte record per point";
  let text: ReturnType<typeof scanner> | undefined;
  if (header) {
    const { elements, little, written, comments } = header, vertex = elements.find(element => element.name === "vertex");
    if (!vertex || !vertex.count) throw none;
    total = vertex.count;
    const { fields } = vertex, indices = names.map(name => seatOf(fields, [name]));
    packed = fields.some(field => field.name.startsWith("packed_"));
    if (!packed && indices.slice(7).every(i => i < 0)) {
      const dc = indices.slice(3, 6);
      if (dc.includes(-1) && dc.some(i => i >= 0)) throw "This PLY needs all three f_dc color fields";
      return null;
    }
    if (fields.some(field => field.size)) throw "A Gaussian PLY needs one number per vertex field";
    const metadata = comments.filter(line => /colou?r|transfer|gamma|primaries|hlg/i.test(line)).join(" ");
    if (/hlg|hybrid.log.gamma|rec.?2020|bt.?2020|display.?p3/i.test(metadata)) throw "This scan uses HLG or wide color primaries. Export it in sRGB";
    linear = /\blinear\b/i.test(metadata);
    from = header.from;
    const offsets: number[] = [];
    stride = 0;
    for (const { kind } of fields) offsets.push(stride), stride += kind[1];
    if (packed) {
      if (written || vertex !== elements[1]) throw "Use a binary SuperSplat PLY with chunk bounds before its vertices";
      const chunks = unpack(elements[0], vertex, little);
      if (from + chunks.length + total * stride > size) throw cut(max(0, floor((size - from - chunks.length) / stride)), total);
      roomFor(chunks.length + 112 * kept(total));
      decode = chunks.open(await slice(from, chunks.length));
      from += chunks.length;
    } else {
      if (indices.includes(-1)) throw "This Gaussian PLY is missing " + names.filter((_, k) => indices[k] < 0).join(", ");
      const before = elements.slice(0, elements.indexOf(vertex));
      if (written) {
        if (total > size - from) throw damaged;
        roomFor(size + kept(total) * 112);
        text = scanner(await slice(from, size - from));
        for (let i = before.reduce((n, element) => n + element.count, 0); i && text.row(); i--) text.pass();
        const seats = fields.map((_, k) => indices.indexOf(k)), scan = text;
        decode = (row, _, _at, i) => {
          if (!scan.row()) throw cut(i, total);
          for (const seat of seats) {
            if (!scan.more()) throw cut(i, total);
            const n = scan.number();
            if (seat >= 0) row[seat] = n;
          }
          scan.pass();
        };
      } else {
        for (const element of before) {
          if (element.fields.some(field => field.size)) throw "Move vertices before lists in this Gaussian PLY";
          from += element.count * element.fields.reduce((sum, field) => sum + field.kind[1], 0);
        }
        decode = (row, view, at) => {
          for (let k = 0; k < indices.length; k++) {
            const j = indices[k];
            row[k] = view[fields[j].kind[0]](at + offsets[j], little);
          }
        };
      }
    }
  }
  if (!text && total > floor((size - from) / stride)) throw cut(max(0, floor((size - from) / stride)), total);
  const count = kept(total), batch = max(1, floor(4 * 2 ** 20 / stride));
  roomFor(112 * count + stride * min(batch, total));
  const position = new Float64Array(3 * count), color = new Float64Array(4 * count), opacity = new Float64Array(count);
  const splat = new Float64Array(3 * count), rotation = new Float64Array(3 * count), row = new Float64Array(14), q = new Float64Array(4), way = new Float64Array(9);
  const dc = 1 / sqrt(4 * PI);
  let view: DataView = new DataView(new ArrayBuffer(0)), first = 0, end = 0, passed = 0;
  for (let i = 0; i < count; i++) {
    const index = pick(i, total);
    if (text) {
      while (passed < index && text.row()) text.pass(), passed++;
      passed++;
    } else if (index >= end) {
      first = index;
      end = min(total, index + batch);
      view = viewOf(await slice(from + first * stride, (end - first) * stride));
    }
    decode(row, view, (index - first) * stride, index);
    for (let k = 0; k < 14; k++) if (!Number.isFinite(row[k])) throw `Splat ${index + 1} has an invalid ${names[k]}`;
    for (let k = 0; k < 3; k++) {
      position[3 * i + k] = k ? -row[k] : row[k];
      const c = max(0, header && !packed ? 0.5 + dc * row[k + 3] : row[k + 3]);
      color[4 * i + k] = linear ? light.display(c) : c;
      splat[3 * i + k] = header ? exp(row[k + 7]) : row[k + 7];
    }
    if (!header && !(row[7] || row[8] || row[9])) throw `Splat ${index + 1} has no size`;
    color[4 * i + 3] = 1;
    opacity[i] = header && !packed ? 1 / (1 + exp(-row[6])) : row[6];
    const norm = hypot(row[10], row[11], row[12], row[13]);
    if (!norm || !Number.isFinite(norm)) throw `Splat ${index + 1} has an invalid rotation`;
    q[0] = row[11] / norm;
    q[1] = -row[12] / norm;
    q[2] = -row[13] / norm;
    q[3] = row[10] / norm;
    axesOf(q, 0, way);
    anglesOf(way, rotation, 3 * i);
  }
  const box = boxOf(three(k => position.subarray(k)), 3), side = max(...box.map(([low, high]) => high - low)), scale = side > 0 ? long / side : 1;
  const middle = box.map(([low, high]) => (low + high) / 2);
  for (let i = 0; i < position.length; i++) {
    position[i] = (position[i] - middle[i % 3]) * scale;
    splat[i] *= scale;
    if (!(splat[i] >= 0 && splat[i] < 1e15)) throw `Splat ${floor(i / 3) + 1} has an invalid scale`;
  }
  return { total, count, position, splat, rotation, color, opacity, half: three(k => (box[k][1] - box[k][0]) * scale / 2) };
}

export async function readCloud(file: string, path: string, signal?: AbortSignal) {
  try {
    const extension = extname(file).toLowerCase(), read = readers[extension];
    if (!read && extension !== ".splat") throw "This is not a file of points that Gemma can read, such as a PLY or LAS";
    const info = await stat(file), { size } = info;
    if (!info.isFile()) throw "This is not a file";
    let bytes: Uint8Array | undefined;
    const slice: Slice = async (at, length) => {
      signal?.throwIfAborted();
      if (!bytes && Reflect.has(globalThis, Symbol.for("gemma.program"))) return new Uint8Array(await Bun.file(file).slice(at, at + length).arrayBuffer());
      bytes ??= await readFile(file, { signal });
      return bytes.subarray(at, at + length);
    };
    if (extension === ".splat" || extension === ".ply") {
      const header = extension === ".ply" ? openPly(await slice(0, min(size, 1 << 20))) : undefined;
      const cloud = await gaussian(slice, size, header);
      if (cloud) return cloud;
      const total = header?.elements.find(element => element.name === "vertex")?.count ?? 0;
      if (header?.written && total > size - header.from) throw damaged;
      roomFor(size + kept(total) * 96);
    }
    return settle(read!(await slice(0, size)));
  } catch (reason) {
    throw fileFault(reason instanceof RangeError ? damaged : reason, path);
  }
}
