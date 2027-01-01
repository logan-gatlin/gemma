import { readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import type { Numbers, Vector2 } from "@gemma/core";
import { fileFault, fileName, stampOf } from "@gemma/core/internal.ts";
import { discrete } from "./past.ts";

const idle = 10_000, columns = 190, lanes = 4;
type Lanes = readonly Vector2[];
export interface Strip { readonly count: number; readonly every: number; readonly flips: number; readonly last?: string | null; readonly columns: readonly Lanes[] }
export interface Kept { readonly frame: string; readonly numbers: Numbers }
export interface Take { readonly seconds: number; readonly times: readonly number[]; readonly count: number; readonly strip: Strip; readonly switches: boolean; at(i: number): unknown }
type Step = { readonly value: unknown } | readonly (number | Numbers)[];
const takes = new Map<string, { readonly stamp: string; readonly take: Take; used: number }>();

export const blank: Strip = Object.freeze({ count: 0, every: 1, columns: [], flips: 0 });

function levelsOf(value: unknown, found: number[] = []) {
  if (typeof value === "number" || typeof value === "boolean") found.push(Number(value));
  else if (value !== null && typeof value === "object")
    for (const part of Array.isArray(value) ? value : Object.values(value)) if (found.length < lanes) levelsOf(part, found);
  return found;
}

const merged = (a: Lanes, b: Lanes) => {
  const [long, short] = a.length < b.length ? [b, a] : [a, b];
  return long.map(([low, high], i): Vector2 => short[i] ? [Math.min(low, short[i][0]), Math.max(high, short[i][1])] : [low, high]);
};

const short = (n: number) => Number.isInteger(n) ? n : Number(Math.abs(n) < 1 ? n.toPrecision(7) : n.toFixed(6));
function packed(part: unknown) {
  if (part === undefined) return "\0";
  if (typeof part === "string" && part.startsWith("\0")) return "\0" + part;
  return part;
}

function parted(value: unknown) {
  const numbers: number[] = [];
  const frame = JSON.stringify(value, function (key, part) {
    if (discrete(this[key])) throw "Value Recorder cannot record maps, sets, dates or typed arrays";
    return Number.isFinite(part) ? numbers.push(short(part)) && 0 : packed(part);
  });
  return { frame, numbers };
}
function whole(frame: unknown, numbers: ArrayLike<number>) {
  let at = 0;
  const filled = (part: unknown): unknown => typeof part === "number" ? numbers[at++]
    : typeof part === "string" && part.startsWith("\0") ? part.slice(1) || undefined
    : Array.isArray(part) ? part.map(filled)
    : part !== null && typeof part === "object" ? Object.fromEntries(Object.entries(part).map(([key, item]) => [key, filled(item)])) : part;
  return filled(frame);
}

export function step(old: Kept | undefined, value: unknown): [Kept, string] {
  const { frame, numbers } = parted(value);
  if (frame !== old?.frame) return [{ frame, numbers }, `{"value":${JSON.stringify(value, (_, part) => Number.isFinite(part) ? short(part) : packed(part))}}`];
  const parts: (number | number[])[] = [];
  let run: number[] = [], end = -Infinity;
  numbers.forEach((n, i) => {
    if (n === old.numbers[i]) return;
    if (i > end + 2) parts.push(i, run = [n]);
    else run.push(...numbers.slice(end, i + 1));
    end = i + 1;
  });
  return [{ frame, numbers }, JSON.stringify(parts)];
}
function framesOf(steps: readonly (readonly [number, Step])[]) {
  let frame: unknown = null, numbers = new Float64Array();
  return steps.map(([, step]) => {
    if ("value" in step) [frame, numbers] = [step.value, Float64Array.from(parted(step.value).numbers)];
    else {
      numbers = numbers.slice();
      for (let i = 0; i < step.length; i += 2) numbers.set(step[i + 1] as Numbers, step[i] as number);
    }
    return { frame, numbers };
  });
}

export function drawn(strip: Strip, values: Iterable<unknown>): Strip {
  let { count, every, flips, last } = strip, rows = [...strip.columns];
  for (const value of values) {
    if (typeof value === "string") {
      if (count && value !== last) flips = 1 - flips;
      last = value;
    }
    const levels = (typeof value === "string" ? [flips] : levelsOf(value)).map((level): Vector2 => [level, level]);
    if (count++ % every) rows[rows.length - 1] = merged(rows[rows.length - 1], levels);
    else rows.push(levels);
    if (rows.length === 2 * columns && count % every === 0) {
      rows = Array.from({ length: columns }, (_, i) => merged(rows[2 * i], rows[2 * i + 1]));
      every *= 2;
    }
  }
  return { count, every, flips, last: last ?? null, columns: rows };
}

function read(file: string, path: string): Take {
  let take;
  try {
    take = JSON.parse(readFileSync(file, "utf8"));
  } catch (error) {
    throw error instanceof SyntaxError ? `This is no recording from Value Recorder: ${path}` : fileFault(error, path);
  }
  const { seconds, steps } = take ?? {};
  if (!(seconds > 0) || !Array.isArray(steps) || steps[0]?.[1]?.value === undefined || steps[0][0] !== 0 ||
    steps.some((pair, i) => !Array.isArray(pair) || !Number.isFinite(pair[0]) || pair[0] > seconds || i && pair[0] <= steps[i - 1][0])) throw `This is no recording from Value Recorder: ${path}`;
  const frames = framesOf(steps), at = (i: number) => whole(frames[i].frame, frames[i].numbers);
  const switches = [...new Set(frames.map(({ frame }) => frame))].some(frame => JSON.stringify(frame).includes("true"));
  return { seconds, times: steps.map(([time]) => time), count: frames.length, at, strip: drawn(blank, frames.values().map((_, i) => at(i))), switches };
}

export function open(path: string) {
  const file = resolve(fileName(path)), now = performance.now();
  let about;
  try {
    about = statSync(file);
  } catch (error) {
    throw fileFault(error, path);
  }
  const stamp = stampOf(about);
  let entry = takes.get(file);
  if (entry?.stamp !== stamp) {
    for (const [name, { used }] of takes) if (now - used > idle) takes.delete(name);
    takes.set(file, entry = { stamp, take: read(file, path), used: now });
  }
  entry.used = now;
  return entry.take;
}
