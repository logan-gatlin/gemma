import { any, array, boolean, equalValues, instruments, literal, members, mesh, number, optional, string, struct, texture, union, type Kind, type Side } from "@gemma/core";

export const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];

export const example = [3, 1, 2];

export const cordColors = jackets.map(color => instruments.tint(color, 0.18));

export function cord(a: number, b: number, from: number, to: number) {
  const middle = (from + to) / 2, [start, end] = [a, b].map(x => x.toFixed(2));
  return `M${start} ${from}C${start} ${middle + 4} ${end} ${middle - 4} ${end} ${to}`;
}

const plain = ({ literal }: Kind) => typeof literal === "string" ? string() : typeof literal === "number" ? number() : typeof literal === "boolean" ? boolean() : undefined;
const kindsOf = (shape: Kind) => members(shape).map(kind => plain(kind) ?? kind);
const isEmpty = (shape: Kind): boolean => shape.literal === null || !!shape.union?.some(isEmpty);
const sized = (a?: Side, b?: Side) => a === b ? a : "*";

function apart(kinds: readonly Kind[]) {
  const found: Kind[] = [];
  for (const kind of kinds) {
    const both = found.map(known => alike(known, kind)), at = both.findIndex(Boolean);
    found.splice(at < 0 ? found.length : at, 1, both[at] ?? kind);
  }
  return found;
}

function covering(shapes: readonly Kind[]): Kind | undefined {
  const [first, ...rest] = shapes;
  if (rest.every(shape => equalValues(shape, first))) return first;
  const own = shapes.map(shape => apart(kindsOf(shape))), all = apart(own.flat());
  if (all.includes(any())) return any();
  if (own.every(({ length }) => length < all.length)) return;
  const kinds = [...all, ...shapes.some(isEmpty) ? [literal(null)] : []];
  return kinds.length > 1 ? union(...kinds) : kinds[0];
}

function field(shapes: readonly Kind[]) {
  const type = covering(shapes.map(shape => shape.optional ?? shape)) ?? any();
  return shapes.length > 1 && !shapes.some(shape => shape.optional) ? type : optional(type);
}

function alike(a: Kind, b: Kind): Kind | undefined {
  if (a.fields && b.fields && a.name === b.name) {
    const records = [a.fields, b.fields], names = Object.keys({ ...a.fields, ...b.fields });
    return struct(Object.fromEntries(names.map(name => [name, field(records.filter(fields => Object.hasOwn(fields, name)).map(fields => fields[name]))])), a.name);
  }
  if (a.mesh && b.mesh) {
    const other = b.mesh;
    return mesh(Object.fromEntries(Object.entries(a.mesh).filter(([name, kind]) => equalValues(kind, other[name]))));
  }
  if (a.texture && b.texture) return texture({ width: sized(a.texture.width, b.texture.width), height: sized(a.texture.height, b.texture.height) });
  const items = a.items && b.items && covering([a.items, b.items]);
  if (!items) return equalValues(a, b) ? a : undefined;
  const marks = (["vector", "name", "points"] as const).filter(mark => a[mark] && a[mark] === b[mark] && (mark !== "points" || items === a.items));
  return Object.assign(array(items, sized(a.length, b.length)), Object.fromEntries(marks.map(mark => [mark, a[mark]])));
}

interface Found { readonly type: Kind; readonly at: number }
export function common(shapes: readonly (Kind | undefined)[], complain: (first: Found, other: Found) => string) {
  let first: Found | undefined;
  for (const [at, shape] of shapes.entries()) for (const kind of shape ? kindsOf(shape) : []) {
    if (kind === "any") continue;
    const type = first ? alike(first.type, kind) : kind;
    if (type) first = { type, at: first?.at ?? at };
    else if (first) throw complain(first, { type: kind, at }) + ".";
  }
  return first?.type;
}
