import type { Vector3 } from "@gemma/core";
import { totalmem } from "node:os";
import { damaged, wholeOf } from "./ply.ts";

type Column = Float64Array;
type Turn = readonly [axis: 0 | 1 | 2, sign: 1 | -1];
export const attributes = ["intensity", "classification", "returnNumber", "numberOfReturns", "gpsTime"] as const;
type Attributes = Partial<Record<typeof attributes[number], Column>>;
export const dimensions = (names: readonly string[]) => {
  const normalized = names.map(name => name.toLowerCase().replaceAll("_", ""));
  return attributes.flatMap(name => {
    const index = normalized.indexOf(name.toLowerCase());
    return index < 0 ? [] : [{ name, index }];
  });
};
export interface Found { readonly attributes?: Attributes; readonly crs?: string; readonly adjusted?: boolean; readonly total: number; readonly place: readonly Column[]; readonly paint?: readonly Column[] | null; readonly whole?: number; readonly opacity?: Column | null; readonly up?: readonly Turn[] }
export interface Survey { readonly crs?: string; readonly adjusted?: boolean; readonly mixed?: boolean; readonly center: Vector3; readonly scale: number }
export interface Cloud extends Attributes { readonly survey: Survey; readonly files?: readonly string[]; readonly splat?: Column; readonly rotation?: Column; readonly total: number; readonly count: number; readonly half: Vector3; readonly position: Column; readonly color: Column | null; readonly opacity: Column | null }
const { floor, max, min } = Math;
export const most = 4_000_000, long = 1000, none = "This file holds no points";
export const upright: readonly Turn[] = [[0, 1], [1, 1], [2, 1]], risen: readonly Turn[] = [[0, 1], [2, 1], [1, -1]];
export const kept = (total: number) => min(total, most), pick = (i: number, total: number) => total > most ? floor(i * total / most) : i;
export const cut = (count: number, promised: number) => `This file ends after ${count.toLocaleString("en")} of its ${promised.toLocaleString("en")} points`;

const tens = Array.from({ length: 16 }, (_, i) => 10 ** i), isBlank = (c: number) => c <= 32 || c === 44 || c === 59, isDigit = (c: number) => c >= 48 && c <= 57;
export function scanner(bytes: Uint8Array, at = 0) {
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
    while (more()) {
      if (list.length === 4096) throw damaged;
      list.push(number());
    }
    pass();
    return list;
  }
  return { get at() { return at; }, pass, more, row, number, numbers };
}

export function lined(scan: ReturnType<typeof scanner>, total: number, wanted: readonly number[]) {
  const last = max(...wanted), columns = wanted.map(() => new Float64Array(kept(total)).fill(NaN));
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

function namedColumns(bytes: Uint8Array): Found | undefined {
  const decoder = new TextDecoder();
  for (let at = 0; at < min(bytes.length, 16384);) {
    const end = bytes.indexOf(10, at);
    if (end < 0 || end > 16384) return;
    const header = decoder.decode(bytes.subarray(at, end)).trim().replaceAll('"', "").replace(/^#\s*/, "").toLowerCase();
    at = end + 1;
    const separator = header.match(/[,;\t]/)?.[0] ?? /\s+/, names = header.split(separator).map(n => n.trim());
    const fields = ["x", "y", "z"].map(name => names.indexOf(name));
    if (fields.includes(-1)) continue;
    const colors = ["red", "green", "blue"].map(name => names.findIndex(n => n === name || n === name[0])), alpha = names.findIndex(n => n === "a" || n === "alpha" || n === "opacity");
    const painted = !colors.includes(-1);
    if (painted) fields.push(...colors);
    if (alpha >= 0) fields.push(alpha);
    const extra = dimensions(names);
    fields.push(...extra.map(f => f.index));
    function rows(visit?: (start: number, stop: number, i: number) => void) {
      let count = 0;
      for (let from = at; from < bytes.length;) {
        const next = bytes.indexOf(10, from), stop = next < 0 ? bytes.length : next;
        while (from < stop && bytes[from] <= 32) from++;
        if (stop - from > 65536) throw "A scan row has more than 65536 characters";
        if (from < stop && bytes[from] !== 35) {
          visit?.(from, stop, count);
          count++;
        }
        from = stop + 1;
      }
      return count;
    }
    const total = rows();
    if (!total) throw none;
    roomFor(bytes.length + kept(total) * (144 + 16 * extra.length));
    const columns = fields.map(() => new Float64Array(kept(total)));
    let i = 0;
    rows((start, stop, n) => {
      if (n !== pick(i, total)) return;
      const line = decoder.decode(bytes.subarray(start, stop));
      const delimited = typeof separator === "string" && line.includes(separator);
      const values = line.includes('"') && delimited ? line.replace(/"((?:[^"]|"")*)"/g, (_, cell: string) => cell.replaceAll(separator, " ")) : line.replaceAll('"', "");
      const cells = values.split(delimited ? separator : /\s+/);
      for (let k = 0; k < fields.length; k++) {
        const raw = cells[fields[k]]?.trim();
        if (!raw) throw "Some rows are missing point coordinates or colors";
        columns[k][i] = Number(raw);
      }
      i++;
    });
    const attributes = Object.fromEntries(extra.map(({ name }, i) => [name, columns[columns.length - extra.length + i]]));
    const opacity = alpha < 0 ? undefined : columns[painted ? 6 : 3], brim = opacity ? wholeOf([opacity]) : 1;
    return { total, attributes, place: columns.slice(0, 3), paint: painted ? columns.slice(3, 6) : null, opacity: opacity?.map(n => n / brim), up: risen };
  }
}

export function readText(bytes: Uint8Array): Found {
  const named = namedColumns(bytes);
  if (named) return named;
  const scan = scanner(bytes), first = scan.row() ? scan.numbers() : [], promised = first.length === 1 ? first[0] : 0, from = promised ? scan.at : 0;
  const rows = scanner(bytes, from), { length: wide } = rows.row() ? rows.numbers() : first;
  if (wide < 3) throw none;
  let total = 1;
  for (; rows.row(); rows.pass()) total++;
  roomFor(bytes.length + kept(total) * 144);
  const start = wide === 7 || wide === 10 ? 4 : 3, sets = [start, start + 3].filter(at => at + 3 <= wide);
  const { columns, whole } = lined(scanner(bytes, from), total, [0, 1, 2, ...sets.flatMap(at => [at, at + 1, at + 2])]), there = total <= most ? whole : total;
  if (there < promised) throw cut(there, promised);
  const paints = sets.map((_, i) => columns.slice(3 * i + 3, 3 * i + 6)).filter(set => set.every(column => column.every(n => !(n < 0))));
  const paint = paints.sort((a, b) => wholeOf(b) - wholeOf(a))[0];
  return { total, place: columns.slice(0, 3), paint, up: risen };
}

export function roomFor(bytes: number) {
  const limit = min(1024, floor(totalmem() / (4 * 2 ** 20)));
  if (bytes > limit * 2 ** 20) throw `This scan exceeds the ${limit} MB limit for loading points`;
}

export function readPtx(bytes: Uint8Array): Found {
  const scan = scanner(bytes), sections: { from: number; count: number; matrix: number[]; color: boolean }[] = [];
  let total = 0;
  while (scan.row()) {
    const [width] = scan.numbers(), [height] = scan.numbers(), count = width * height;
    if (!Number.isSafeInteger(count) || count <= 0 || count > bytes.length || sections.length >= 100000) throw damaged;
    for (let i = 0; i < 4; i++) if (scan.numbers().length !== 3) throw damaged;
    const matrix = Array.from({ length: 4 }, () => scan.numbers()).flat(), from = scan.at;
    if (matrix.length !== 16 || !matrix.every(Number.isFinite)) throw damaged;
    const fields = scan.numbers().length;
    if (fields !== 4 && fields !== 7) throw damaged;
    for (let i = 1; i < count; i++) {
      if (!scan.row()) throw cut(i, count);
      scan.pass();
    }
    sections.push({ from, count, matrix, color: fields === 7 });
    total += count;
  }
  if (!total) throw none;
  roomFor(bytes.length + kept(total) * 144);
  const columns = () => Array.from({ length: 3 }, () => new Float64Array(kept(total)));
  const place = columns(), paint = sections.some(s => s.color) ? columns() : null;
  let n = 0, i = 0;
  for (const { from, count, matrix: m, color } of sections) {
    const rows = scanner(bytes, from);
    for (let j = 0; j < count; j++, n++) {
      if (!rows.row()) throw damaged;
      if (n === pick(i, total)) {
        const [x, y, z, intensity, r, g, b] = rows.numbers();
        for (let k = 0; k < 3; k++) {
          place[k][i] = x || y || z || intensity ? m[k] * x + m[k + 4] * y + m[k + 8] * z + m[k + 12] : NaN;
          if (paint) paint[k][i] = color ? [r, g, b][k] : 255;
        }
        i++;
        continue;
      }
      rows.pass();
    }
  }
  return { total, place, paint, whole: 255, up: risen };
}
