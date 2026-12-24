import { any, isDimension, union } from "@gemma/core";

const isObject = x => x !== null && typeof x === "object";
const isLength = x => x === "*" || typeof x === "number" || isDimension(x);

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

const members = shape => shape.union ? shape.union.flatMap(members) : shape.literal === null ? [] : [shape];
const plural = name => name.replace(/([^aeiou])y$/, "$1ie").replace(/(s|x|ch|sh)$/, "$1e") + "s";
const thing = name => [(/^[aeiou]/.test(name) ? "an " : "a ") + name, plural(name)];
const set = name => [name, "sets of " + name];
const series = (names, word) => names.length > 1 ? `${names.slice(0, -1).join(", ")} ${word} ${names.at(-1)}` : names[0] ?? "";
const names = { any: ["anything", "values"], number: thing("number"), string: ["text", "text"], boolean: ["true or false", "true or false"] };
const pictures = { r8: "mask", r32f: "data map", rgba16f: "raw image" };

export function describe(shape, many = 0) {
  if (shape.vector && Number.isInteger(shape.length)) return set(shape.length + (shape.length === 1 ? " number" : " numbers"))[many];
  if (shape.items) return (many ? "lists of " : "a list of ") + describe(shape.items, 1);
  if (shape.texture) return thing(pictures[shape.texture.format] ?? "image")[many];
  if (shape.audio) return "sound";
  if (shape.mesh) return thing("mesh")[many];
  if (shape.fields) return (shape.name ? thing(shape.name) : set(series(Object.keys(shape.fields), "and")))[many];
  if (shape.tuple) return set(series(shape.tuple.map(item => describe(item)), "and"))[many];
  if (shape.union) return series([...new Set(members(shape).map(member => describe(member, many)))], "or");
  return names[shape.literal === undefined ? shape : typeof shape.literal][many];
}

export function itemOf(shape) {
  const items = members(shape).flatMap(list => list.tuple ?? list.items ?? []).flatMap(members);
  const kinds = [...new Map(items.map(item => [JSON.stringify(item), item])).values()];
  return kinds.length > 1 ? union(...kinds) : kinds[0] ?? any();
}

export const lengthOf = shape => shape.tuple?.length ?? shape.length ?? "*";

export const isNested = shape => shape.union ? shape.union.some(isNested)
  : !!shape.items && !shape.vector;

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
