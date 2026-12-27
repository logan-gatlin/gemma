import { extname } from "node:path";
import type { Vector3 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { readBytes } from "@gemma/graphics/image-file.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { damaged, openPly, type Element, type Field } from "./ply.ts";

type Column = Float64Array;
type Turn = readonly [axis: 0 | 1 | 2, sign: 1 | -1];
interface Found { readonly total: number; readonly place: readonly Column[]; readonly paint?: readonly Column[] | null; readonly whole?: number; readonly opacity?: Column | null; readonly up?: readonly Turn[] }
export interface Cloud { readonly total: number; readonly count: number; readonly half: Vector3; readonly position: Column; readonly color: Column | null; readonly opacity: Column | null }
const { exp, floor, max, min } = Math;
const most = 4_000_000, long = 1000, none = "This file holds no points", packed = "This file is packed. Save it as .las to open it";
const upright: readonly Turn[] = [[0, 1], [1, 1], [2, 1]], risen: readonly Turn[] = [[0, 1], [2, 1], [1, -1]], tipped: readonly Turn[] = [[0, 1], [1, -1], [2, -1]];
const viewOf = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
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
  const indexOf = (...names: readonly string[]) => fields.findIndex(({ name, size }) => !size && names.includes(name));
  const place = [indexOf("x"), indexOf("y"), indexOf("z")], waves = [0, 1, 2].map(i => indexOf("f_dc_" + i)), splat = !waves.includes(-1);
  const plain = [["red", "r", "diffuse_red"], ["green", "g", "diffuse_green"], ["blue", "b", "diffuse_blue"]].map(names => indexOf(...names));
  const paint = splat ? waves : plain, veil = splat ? indexOf("opacity") : indexOf("alpha", "a", "diffuse_alpha");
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
  const spots = columns.slice(0, 3), paints = paint.includes(-1) ? null : columns.slice(3, 6), opacity = veil < 0 ? null : columns[columns.length - 1];
  if (splat) return { total, place: spots, paint: paints?.map(column => column.map(n => 0.5 + 0.282 * n)), whole: 1, opacity: opacity?.map(n => 1 / (1 + exp(-n))), up: tipped };
  const brim = (i: number, columns: readonly Column[]) => fields[i].kind[1] === 1 ? 255 : wholeOf(columns), clear = opacity ? brim(veil, [opacity]) : 1;
  return { total, place: spots, paint: paints, whole: paints ? brim(paint[0], paints) : 1, opacity: opacity?.map(n => n / clear) };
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

function wholeOf(columns: readonly Column[]) {
  let top = 0;
  for (const column of columns) for (const n of column) if (n > top) top = n;
  return top <= 1 ? 1 : top <= 255 ? 255 : 65535;
}

function boxOf(place: readonly Column[]) {
  const spans = place.map(column => {
    let low = Infinity, high = -Infinity;
    for (const n of column) low = min(low, n), high = max(high, n);
    return [low, high];
  });
  const step = max(1, floor(place[0].length / 50_000)), size = (spans: readonly (readonly number[])[]) => max(...spans.map(([low, high]) => high - low));
  const inner = place.map(column => {
    const some = Float64Array.from({ length: floor(column.length / step) }, (_, i) => column[i * step]).sort(), rim = floor(some.length / 100);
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

export async function readCloud(file: string, path: string, signal?: AbortSignal) {
  const bytes = await readBytes(file, signal, path), read = readers[extname(file).toLowerCase()];
  try {
    if (!read) throw "This is not a file of points that Gemma can read, such as a PLY or LAS";
    return settle(read(bytes));
  } catch (reason) {
    throw typeof reason === "string" || reason instanceof RangeError ? `${typeof reason === "string" ? reason : damaged}: ${path}` : reason;
  }
}
