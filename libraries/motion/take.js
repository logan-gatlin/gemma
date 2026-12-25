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
  const { hz, values } = take ?? {};
  if (!(hz > 0) || !Array.isArray(values) || !values.length) throw `This is no take of a Tape: ${path}`;
  return { hz, values, strip: drawn(blank, values), switches: values.some(value => JSON.stringify(value)?.includes("true")) };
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
