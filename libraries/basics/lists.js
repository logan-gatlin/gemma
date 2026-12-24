import { any, isDimension, union } from "@gemma/core";

const isObject = x => x !== null && typeof x === "object";
const isLength = x => x === "*" || typeof x === "number" || isDimension(x);

function join(a, b) {
  if (isLength(a) && isLength(b)) return a === b ? a : "*";
  if (!isObject(a) || !isObject(b)) return a === b ? a : undefined;
  if (typeof a.literal === "number") return a.literal === b.literal ? a : undefined;
  const keys = Object.keys(a);
  if (Array.isArray(a) !== Array.isArray(b) || keys.length !== Object.keys(b).length) return;
  const pairs = keys.map(key => [key, Object.hasOwn(b, key) ? join(a[key], b[key]) : undefined]);
  if (pairs.some(([, value]) => value === undefined)) return;
  return Array.isArray(a) ? pairs.map(([, value]) => value) : Object.fromEntries(pairs);
}

const members = shape => shape.union ? shape.union.flatMap(members) : shape.literal === null ? [] : [shape];
const names = { number: ["a number", "numbers"], string: ["text", "texts"], boolean: ["a boolean", "booleans"] };

export function describe(shape, many = 0) {
  if (shape.items) return (many ? "lists of " : "a list of ") + describe(shape.items, 1);
  return names[shape]?.[many] ?? (typeof shape === "string" ? shape : Object.keys(shape)[0]);
}

export function itemOf(shape) {
  const items = members(shape).flatMap(list => list.tuple ?? list.items ?? []).flatMap(members);
  const kinds = [...new Map(items.map(item => [JSON.stringify(item), item])).values()];
  return kinds.length > 1 ? union(...kinds) : kinds[0] ?? any();
}

export const lengthOf = shape => shape.tuple?.length ?? shape.length ?? "*";

export const isNested = shape => shape.union ? shape.union.some(isNested)
  : !!shape.items && (shape.items !== "number" || !Number.isInteger(shape.length));

export function common(shapes, complain) {
  let type, first;
  shapes.forEach((shape, i) => {
    for (const member of shape === undefined ? [] : members(shape)) {
      const kind = member.literal === undefined ? member : typeof member.literal;
      if (kind === "any") continue;
      const both = type === undefined ? kind : join(type, kind);
      if (both === undefined) throw complain({ type, first: first + 1 }, { type: kind, at: i + 1 }) + ". A list holds one type.";
      first ??= i;
      type = both;
    }
  });
  return type;
}

export function mustMatch(names, a, b) {
  if (a.length !== b.length) throw RangeError(`${names[0]} has ${a.length} ${a.length === 1 ? "item" : "items"}, but ${names[1]} has ${b.length}`);
}
