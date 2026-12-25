import { instruments, members } from "@gemma/core";

export const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];

export const example = [3, 1, 2];

export const cordColors = jackets.map(color => instruments.tint(color, 0.18));

export function cord(a, b, from, to) {
  const middle = (from + to) / 2, [start, end] = [a, b].map(x => x.toFixed(2));
  return `M${start} ${from}C${start} ${middle + 4} ${end} ${middle - 4} ${end} ${to}`;
}

const isObject = x => x !== null && typeof x === "object";
const isLength = x => x === "*" || typeof x === "number";

const marks = ["vector", "name"];

function join(a, b, ports = false) {
  if (isLength(a) && isLength(b)) return a === b ? a : "*";
  if (!isObject(a) || !isObject(b)) return a === b ? a : undefined;
  if (typeof a.literal === "number") return a.literal === b.literal ? a : undefined;
  const isMark = key => !ports && marks.includes(key), keysOf = shape => Object.keys(shape).filter(key => !isMark(key));
  const keys = keysOf(a);
  if (Array.isArray(a) !== Array.isArray(b) || keys.length !== keysOf(b).length) return;
  const pairs = keys.map(key => [key, Object.hasOwn(b, key) ? join(a[key], b[key], !ports && (key === "fields" || key === "mesh")) : undefined]);
  if (pairs.some(([, value]) => value === undefined)) return;
  if (Array.isArray(a)) return pairs.map(([, value]) => value);
  return Object.fromEntries([...pairs, ...Object.entries(a).filter(([key, value]) => isMark(key) && b[key] === value)]);
}

export function common(shapes, complain) {
  let type, first;
  shapes.forEach((shape, i) => {
    for (const member of shape === undefined ? [] : members(shape)) {
      const kind = member.literal === undefined ? member : typeof member.literal;
      if (kind === "any") continue;
      const both = type === undefined ? kind : join(type, kind);
      if (both === undefined) throw complain({ type, first }, { type: kind, at: i }) + ". A list holds one type.";
      first ??= i;
      type = both;
    }
  });
  return type;
}
