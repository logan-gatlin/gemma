import { any, array, boolean, color, gp, mesh, number, optional, string, struct, union, vector, type Kind } from "@gemma/core";
import { itemOf, kindsOf, lengthOf, oneOf, equalValues, literal } from "@gemma/core/internal.ts";
import type { Pen } from "@gemma/ui";

export const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];

export const example = [3, 1, 2];

export const chipWidth = (kind: Kind, value: unknown) => kindsOf(kind).some(k => k.name === "color" || k.type === "texture") || typeof value === "number" || typeof value === "boolean" ? 34 : 52;

export function chip(p: Pen, value: unknown, x: number, y: number, width: number, height: number, type?: Kind, opacity = 1) {
  if (type?.fields && value && typeof value === "object") {
    const record = value, keys = Object.keys(type.fields), name = keys.find(key => typeof Reflect.get(record, key) === "string") ?? keys[0];
    if (name) {
      const part = Reflect.get(record, name);
      value = typeof part === "number" ? name + " " + part : part;
      type = type.fields[name];
    }
  }
  const left = x - width / 2, top = y - height / 2;
  if (value == null) return p.show(null, left, top, width, height, { stroke: "#91a0a4", radius: 3, opacity });
  p.rect(left, top, width, height, { fill: ["#fffef9", "#efede4"], radius: 3, lift: height > 30 ? 3 : 1, opacity });
  const color = type && kindsOf(type).some(k => k.type === "sound") ? "bright" : undefined;
  p.show(value, left + 2, top + 2, width - 4, height - 4, { size: height * 0.5, color, opacity, type: Array.isArray(value) ? type : undefined });
}

export const cordColors = jackets.map(color => gp.blend(color, "#ffffff", 0.18));

export function cord(a: number, b: number, from: number, to: number) {
  const middle = (from + to) / 2, [start, end] = [a, b].map(x => x.toFixed(2));
  return `M${start} ${from}C${start} ${middle + 4} ${end} ${middle - 4} ${end} ${to}`;
}

const plain = ({ literal }: Kind) => typeof literal === "string" ? string() : typeof literal === "number" ? number() : typeof literal === "boolean" ? boolean() : undefined;
const piecesOf = (type: Kind) => kindsOf(type).map(kind => kind.name === "color" ? color() : plain(kind) ?? kind);
const isEmpty = (type: Kind): boolean => type.literal === null || !!type.union?.some(isEmpty);

function apart(kinds: readonly Kind[]) {
  const found: Kind[] = [];
  for (const kind of kinds) {
    const both = found.map(known => alike(known, kind)), at = both.findIndex(Boolean);
    found.splice(at < 0 ? found.length : at, 1, both[at] ?? kind);
  }
  return found;
}

function covering(types: readonly Kind[]): Kind | undefined {
  const [first, ...rest] = types;
  if (rest.every(type => equalValues(type, first))) return first;
  const own = types.map(type => apart(piecesOf(type))), all = apart(own.flat());
  if (all.some(({ type }) => type === "any")) return any();
  if (own.every(({ length }) => length < all.length)) return;
  return oneOf([...all, ...types.some(isEmpty) ? [literal(null)] : []]);
}

function field(types: readonly Kind[]) {
  const type = covering(types.map(type => type.optional ?? type)) ?? any();
  return types.length > 1 && !types.some(type => type.optional) ? type : optional(type);
}

function alike(a: Kind, b: Kind): Kind | undefined {
  if (equalValues(a, b)) return a;
  if (a.fields && b.fields && a.name === b.name) {
    const records = [a.fields, b.fields], names = Object.keys({ ...a.fields, ...b.fields });
    return struct(Object.fromEntries(names.map(name => [name, field(records.filter(fields => Object.hasOwn(fields, name)).map(fields => fields[name]))])), a.name);
  }
  if (a.mesh && b.mesh) {
    const other = b.mesh;
    return mesh(Object.fromEntries(Object.entries(a.mesh).filter(([name, kind]) => equalValues(kind, other[name]))));
  }
  const both = union(a, b), lists = kindsOf(both), length = lengthOf(both), all = (type: string) => lists.every(list => list.type === type);
  if (!lists.every(({ items }) => items)) return;
  if (lists.every(list => list.type === "vector" || list.type === "color")) return length ? vector(length) : itemOf(array(both));
  const items = covering([itemOf(a), itemOf(b)]);
  return items && (all("points") && equalValues(a.items, b.items) ? { ...a, length } : array(items, length));
}

interface Found { readonly type: Kind; readonly at: number }
export function common(types: readonly (Kind | undefined)[], complain: (first: Found, other: Found) => string) {
  let first: Found | undefined;
  for (const [at, type] of types.entries()) for (const piece of type ? piecesOf(type) : []) {
    if (piece.type === "any") continue;
    const both = first ? alike(first.type, piece) : piece;
    if (both) first = { type: both, at: first?.at ?? at };
    else if (first) throw complain(first, { type: piece, at }) + ".";
  }
  return first?.type;
}
