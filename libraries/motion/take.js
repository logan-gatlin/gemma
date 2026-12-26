import { readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { fileFault } from "@gemma/core";

const idle = 10_000, columns = 190, lanes = 4;
const takes = new Map();

export const blank = Object.freeze({ count: 0, every: 1, columns: [], flips: 0 });

function levelsOf(value, found = []) {
  if (typeof value === "number" || typeof value === "boolean") found.push(Number(value));
  else if (value !== null && typeof value === "object")
    for (const part of Array.isArray(value) ? value : Object.values(value)) if (found.length < lanes) levelsOf(part, found);
  return found;
}

const merged = (a, b) => {
  const [long, short] = a.length < b.length ? [b, a] : [a, b];
  return long.map(([low, high], i) => short[i] ? [Math.min(low, short[i][0]), Math.max(high, short[i][1])] : [low, high]);
};

const short = n => Number.isInteger(n) ? n : Number(Math.abs(n) < 1 ? n.toPrecision(7) : n.toFixed(6));
function parted(value) {
  const numbers = [];
  return { frame: JSON.stringify(value, (_, part) => Number.isFinite(part) ? numbers.push(short(part)) && 0 : part), numbers };
}
function whole(frame, numbers) {
  let at = 0;
  const filled = part => typeof part === "number" ? numbers[at++]
    : Array.isArray(part) ? part.map(filled)
    : part !== null && typeof part === "object" ? Object.fromEntries(Object.entries(part).map(([key, item]) => [key, filled(item)])) : part;
  return filled(frame);
}

export function step(old, value) {
  const { frame, numbers } = parted(value);
  if (frame !== old?.frame) return [{ frame, numbers }, `{"value":${JSON.stringify(value, (_, part) => Number.isFinite(part) ? short(part) : part)}}`];
  const parts = [];
  let end = -Infinity;
  numbers.forEach((n, i) => {
    if (n === old.numbers[i]) return;
    if (i > end + 2) parts.push(i, [n]);
    else parts.at(-1).push(...numbers.slice(end, i + 1));
    end = i + 1;
  });
  return [{ frame, numbers }, JSON.stringify(parts)];
}
function framesOf(steps) {
  let frame, numbers;
  return steps.map(step => {
    if (Array.isArray(step)) {
      numbers = numbers.slice();
      for (let i = 0; i < step.length; i += 2) numbers.set(step[i + 1], step[i]);
    } else [frame, numbers] = [step.value, Float64Array.from(parted(step.value).numbers)];
    return { frame, numbers };
  });
}

export function drawn(strip, values) {
  let { count, every, flips, last } = strip, rows = [...strip.columns];
  for (const value of values) {
    if (typeof value === "string") {
      if (count && value !== last) flips = 1 - flips;
      last = value;
    }
    const levels = (typeof value === "string" ? [flips] : levelsOf(value)).map(level => [level, level]);
    if (count++ % every) rows[rows.length - 1] = merged(rows.at(-1), levels);
    else rows.push(levels);
    if (rows.length === 2 * columns && count % every === 0) {
      rows = Array.from({ length: columns }, (_, i) => merged(rows[2 * i], rows[2 * i + 1]));
      every *= 2;
    }
  }
  return { count, every, flips, last: last ?? null, columns: rows };
}

function read(file, path) {
  let take;
  try {
    take = JSON.parse(readFileSync(file, "utf8"));
  } catch (error) {
    throw error instanceof SyntaxError ? `This is no take of a Tape: ${path}` : fileFault(error, path);
  }
  const { hz, steps } = take ?? {};
  if (!(hz > 0) || !Array.isArray(steps) || steps[0]?.value === undefined) throw `This is no take of a Tape: ${path}`;
  const frames = framesOf(steps), at = i => whole(frames[i].frame, frames[i].numbers);
  const switches = [...new Set(frames.map(({ frame }) => frame))].some(frame => JSON.stringify(frame).includes("true"));
  return { hz, count: frames.length, at, strip: drawn(blank, frames.values().map((_, i) => at(i))), switches };
}

export function open(path) {
  const file = resolve(path), now = performance.now();
  let about;
  try {
    about = statSync(file);
  } catch (error) {
    throw fileFault(error, path);
  }
  const stamp = `${about.mtimeMs} ${about.size}`;
  if (takes.get(file)?.stamp !== stamp) {
    for (const [name, { used }] of takes) if (now - used > idle) takes.delete(name);
    takes.set(file, { stamp, take: read(file, path) });
  }
  const entry = takes.get(file);
  entry.used = now;
  return entry.take;
}
