import { any, boolean, instruments, literal, members, number, optional, string, struct, union, type Kind, type Shape, type Table } from "@gemma/core";

export const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];

export const example = [3, 1, 2];

export const cordColors = jackets.map(color => instruments.tint(color, 0.18));

export function cord(a: number, b: number, from: number, to: number) {
  const middle = (from + to) / 2, [start, end] = [a, b].map(x => x.toFixed(2));
  return `M${start} ${from}C${start} ${middle + 4} ${end} ${middle - 4} ${end} ${to}`;
}

const isObject = (x: unknown): x is Shape & Table<unknown> => x !== null && typeof x === "object";
const isLength = (x: unknown) => x === "*" || typeof x === "number";

const marks = ["vector", "name"];

const plain = ({ literal }: Kind) => typeof literal === "string" ? string() : typeof literal === "number" ? number() : typeof literal === "boolean" ? boolean() : undefined;
const kindsOf = (shape: Kind) => members(shape).map(kind => plain(kind) ?? kind);
const isEmpty = (shape: Kind): boolean => shape.literal === null || !!shape.union?.some(isEmpty);

function field(shapes: readonly Kind[], all: boolean) {
  const bare = shapes.map(shape => shape.optional ?? shape), kinds = bare.flatMap(kindsOf);
  const [first, ...rest] = kinds, type = !kinds.includes(any()) && rest.reduce<Kind | undefined>((a, b) => a && join(a, b), first) || any();
  const full = type !== "any" && bare.some(isEmpty) ? union(type, literal(null)) : type;
  return all && !shapes.some(shape => shape.optional) ? full : optional(full);
}

function record(...records: readonly Table<Kind>[]) {
  const names = [...new Set(records.flatMap(fields => Object.keys(fields)))];
  return struct(Object.fromEntries(names.map(name => {
    const shapes = records.filter(fields => Object.hasOwn(fields, name)).map(fields => fields[name]);
    return [name, field(shapes, shapes.length === records.length)];
  })));
}

function join(a: Kind, b: Kind): Kind | undefined;
function join(a: unknown, b: unknown, ports: boolean): unknown;
function join(a: unknown, b: unknown, ports = false): unknown {
  if (isLength(a) && isLength(b)) return a === b ? a : "*";
  if (!isObject(a) || !isObject(b)) return a === b ? a : undefined;
  if (!ports && a.fields && b.fields && !a.name && !b.name) return record(a.fields, b.fields);
  if (typeof a.literal === "number") return a.literal === b.literal ? a : undefined;
  const isMark = (key: string) => !ports && marks.includes(key), keysOf = (shape: object) => Object.keys(shape).filter(key => !isMark(key));
  const keys = keysOf(a);
  if (Array.isArray(a) !== Array.isArray(b) || keys.length !== keysOf(b).length) return;
  const pairs = keys.map(key => [key, Object.hasOwn(b, key) ? join(a[key], b[key], !ports && (key === "fields" || key === "mesh")) : undefined]);
  if (pairs.some(([, value]) => value === undefined)) return;
  if (Array.isArray(a)) return pairs.map(([, value]) => value);
  return Object.fromEntries([...pairs, ...Object.entries(a).filter(([key, value]) => isMark(key) && b[key] === value)]);
}

interface Found { readonly type: Kind; readonly at: number }
export function common(shapes: readonly (Kind | undefined)[], complain: (first: Found, other: Found) => string) {
  let first: Found | undefined;
  for (const [at, shape] of shapes.entries()) for (const kind of shape ? kindsOf(shape) : []) {
    if (kind === "any") continue;
    const type = first ? join(first.type, kind) : kind;
    if (type) first = { type, at: first?.at ?? at };
    else if (first) throw complain(first, { type: kind, at }) + ".";
  }
  return first?.type;
}
