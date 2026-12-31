import type { Kind } from "../libraries/core/types.ts";
import type { TypeForm } from "./signatures.ts";

type Runtime<F> = F extends { parts: unknown } ? Omit<F, "parts"> & { parts: Kind[] }
  : F extends { body: unknown } ? Omit<F, "body"> & { body: Kind } : F;
type Native = Runtime<Extract<TypeForm, { parts: unknown } | { body: unknown } | { type: "date" | "buffer" | "bigint" | "reference" }>>;

export type Branch = Kind & { readonly parts?: readonly Kind[]; readonly body?: Kind; readonly index?: Kind };
export type Collection = Map<unknown, unknown> | Set<unknown>;

export function contents(value: object): Iterable<unknown> {
  if (Array.isArray(value) || value instanceof Set) return value;
  if (value instanceof Map) return value.entries().flatMap(pair => pair);
  return Object.values(value);
}

export function collection(value: Collection, visit: (value: unknown, i: number, key: boolean) => unknown): Collection {
  let i = 0;
  if (value instanceof Set) {
    const made = new Set();
    for (const item of value) made.add(visit(item, i++, false));
    return made;
  }
  const made = new Map();
  for (const [key, item] of value) made.set(visit(key, i, true), visit(item, i++, false));
  return made;
}

export function sameContents(a: Collection, b: Collection, same: (a: unknown, b: unknown) => boolean) {
  if (a.size !== b.size || (a instanceof Map) !== (b instanceof Map)) return false;
  const other = contents(b)[Symbol.iterator]();
  for (const item of contents(a)) if (!same(item, other.next().value)) return false;
  return true;
}

export const isCollection = (value: unknown): value is Collection => value instanceof Map || value instanceof Set;
export const date = (value: unknown): value is Date => value instanceof Date || Object.prototype.toString.call(value) === "[object Date]";

export function storedView(view: ArrayBufferView) {
  return view.buffer instanceof SharedArrayBuffer ? [-1n, view] : view;
}

export function restoredView(value: object) {
  if (!Array.isArray(value) || value[0] !== -1n || !ArrayBuffer.isView(value[1])) return;
  const view = value[1], buffer = new SharedArrayBuffer(view.byteLength);
  new Uint8Array(buffer).set(new Uint8Array(view.buffer, view.byteOffset, view.byteLength));
  return new (view.constructor as new (buffer: SharedArrayBuffer) => NodeJS.TypedArray)(buffer);
}

export function ordinary(value: unknown): boolean {
  return !value || typeof value !== "object" || !ArrayBuffer.isView(value) && !isCollection(value) && !date(value) && Object.values(value).every(ordinary);
}

export const native = (kind: Kind) => kind as unknown as Native;
export function acceptsBuffer(kind: Kind, shared: boolean) {
  const storage = native(kind);
  return storage.type === "buffer" && storage.shared === shared;
}
export function branches({ parts, body, index }: Branch, visit: (part: Kind) => Kind) {
  return { ...parts && { parts: parts.map(visit) }, ...body && { body: visit(body) }, ...index && { index: visit(index) } };
}

const expanded = new WeakMap<Kind, Kind>();
export function unfold(spec: Kind): Kind {
  const kind = native(spec);
  if (kind.type !== "recursive") return spec;
  const { id } = kind, known = expanded.get(spec);
  if (known) return known;
  const { nullable, ...whole } = spec as Kind & { nullable?: boolean };
  const nested = nullable ? whole : spec;
  function visit(part: unknown): unknown {
    if (!part || typeof part !== "object") return part;
    if (Array.isArray(part)) return part.map(visit);
    const node = native(part as Kind);
    if ((node.type === "reference" || node.type === "recursive") && node.id === id)
      return node.type === "reference" ? nested : part;
    return Object.fromEntries(Object.entries(part).map(([name, value]) => [name, visit(value)]));
  }
  const body = visit(kind.body) as Kind;
  expanded.set(spec, body);
  if (nullable) expanded.set(nested, body);
  return body;
}

type Tuple = Extract<Native, { type: "tuple" }>;
export function tuplePart({ parts, rest }: Tuple, i: number, length: number) {
  return parts[rest !== undefined && i >= rest ? Math.max(rest, parts.length - length + i) : i];
}

function hole(kind: Kind, text: string): boolean {
  if (kind.union) return kind.union.some(part => hole(part, text));
  if (Object.hasOwn(kind, "literal")) return text === String(kind.literal);
  if (kind.type === "number") return !!text && Number.isFinite(Number(text));
  if (kind.type === "boolean") return text === "true" || text === "false";
  if (kind.type === "undefined") return text === "undefined";
  const other = native(kind);
  if (other.type === "bigint") return /^-?(?:0|[1-9]\d*|0[xX][0-9a-fA-F]+|0[bB][01]+|0[oO][0-7]+)$/.test(text);
  if (other.type === "template") return template(other, text);
  return kind.type === "string" || kind.type === "any" || kind.type === "address";
}

export function template({ texts, parts }: Extract<Native, { type: "template" }>, value: string) {
  const last = texts[parts.length];
  if (!value.startsWith(texts[0]) || !value.endsWith(last) || value.length < texts[0].length + last.length) return false;
  let start = texts[0].length;
  for (let i = 0; i < parts.length; i++) {
    const sep = texts[i + 1];
    const end = i + 1 === parts.length ? value.length - last.length : sep ? value.indexOf(sep, start) : start + 1;
    if (end < start || !hole(parts[i], value.slice(start, end))) return false;
    start = end + sep.length;
  }
  return true;
}
