import { any, array, boolean, color, number, string, type Color, type Kind, type Table } from "@gemma/core";
import { plural, kindsOf, mediaIn } from "@gemma/core/internal.ts";
import { words } from "@gemma/ui";

const types = { number: number(), string: string(), boolean: boolean(), color: color(), any: any() };
export type Type = keyof typeof types;
type Step = string | number | true;
export type Path = readonly Step[];
interface Sort { readonly type?: Type; readonly lists: number }
interface Tint extends Sort { readonly type: "color" }
export interface Picked { readonly port: string; readonly path: Path; readonly type: Type; readonly lists: number }
type Found = Omit<Picked, "port">;

const labels: Table<string> = { number: "a number", string: "a text", boolean: "true or false", color: "a color", object: "a record" };
const own = Object.hasOwn, known = (value: unknown) => value !== null && value !== undefined;
export const isColor = (value: unknown): value is Color => Array.isArray(value) && (value.length === 3 || value.length === 4) && value.every(Number.isFinite);
const fits = (value: unknown, type: Type) => type === "any" || (type === "color" ? isColor(value) : typeof value === type);

export const isType = (name: unknown): name is Type => typeof name === "string" && own(types, name);
const isObject = (value: unknown): value is Record<string, unknown> => known(value) && typeof value === "object" && !Array.isArray(value);
export const isRecord = (value: unknown): value is Record<string, unknown> => isObject(value) && !mediaIn(value, false) && !ArrayBuffer.isView(value);

const counts = (name: string) => String(Number(name) >>> 0) === name && name !== "4294967295";

function inOrder(names: string[]) {
  const first = names.findIndex(name => !counts(name));
  if (first < 1) return names;
  return [...names.filter(name => !counts(name)), ...names.filter(counts)];
}

const part = (value: unknown, step: string | number): unknown => typeof step === "number" ? Array.isArray(value) ? value[step] : undefined
  : isObject(value) && own(value, step) ? value[step] : undefined;

function fit(value: unknown, type: Type, lists: number): unknown {
  if (lists && Array.isArray(value)) return value.map(item => fit(item, type, lists - 1));
  if (lists || !known(value) || !fits(value, type)) return null;
  return type === "color" && Array.isArray(value) && value.length === 3 ? [...value, 1] : value;
}

function take(value: unknown, path: Path, type: Type, lists: number, i = 0): unknown {
  for (; i < path.length; i++) {
    const step = path[i];
    if (step === true) break;
    value = part(value, step);
  }
  if (i === path.length) return fit(value, type, lists);
  if (!known(value)) return null;
  const items = Array.isArray(value) ? value : [value], taken = new Array<unknown>(items.length);
  for (let k = 0; k < taken.length; k++) taken[k] = take(items[k], path, type, lists, i + 1);
  return taken;
}

const depth = ({ path, lists }: Found) => path.filter(step => step === true).length + lists;

export const pickFrom = (data: unknown, { path, type, lists }: Found) => take(data, path, type, lists);

export function gather(value: unknown, path: Path, most = Infinity, i = 0, found: unknown[] = []) {
  const step = path[i];
  if (i === path.length || !known(value)) found.push(value);
  else if (step !== true) gather(part(value, step), path, most, i + 1, found);
  else for (const item of Array.isArray(value) ? value : [value]) {
    if (found.length >= most) break;
    gather(item, path, most, i + 1, found);
  }
  return found;
}

function merge(a: Sort | undefined, b: Sort): Sort {
  if (!a) return b;
  if (a.lists === b.lists) return { type: a.type === b.type ? a.type : a.type && b.type ? "any" : a.type ?? b.type, lists: a.lists };
  const [less, more] = a.lists < b.lists ? [a, b] : [b, a];
  return less.type ? { type: "any", lists: less.lists } : more;
}

function kindOf(value: unknown): Sort {
  const name: string = typeof value;
  if (!Array.isArray(value)) return { type: isType(name) ? name : "any", lists: 0 };
  let inner: Sort | undefined;
  for (const item of value) if (known(item)) inner = merge(inner, kindOf(item));
  return { type: inner?.type, lists: (inner?.lists ?? 0) + 1 };
}

export function typeAt(data: unknown, path: Path, tint?: Tint) {
  const { type = "any", lists } = kindOf(gather(data, path));
  return tint ?? { type, lists: lists - 1 };
}

function shapeAt(shape: Kind | undefined, path: Path): Kind | undefined {
  const kinds = kindsOf(shape?.optional ?? shape), shade = kinds.length > 1 && isTint(kinds), [step, ...rest] = path;
  if (kinds.length !== 1 && !shade) return;
  const [{ type, items, fields }] = kinds;
  if (!path.length) return JSON.stringify(shape).includes('"any"') ? undefined : shade ? color() : kinds[0];
  if (typeof step === "string") return fields && own(fields, step) ? shapeAt(fields[step], rest) : undefined;
  if (!items || step === true && type === "vector") return;
  const inner = shapeAt(items, rest);
  return step === true && inner ? array(inner) : inner;
}

const isTint = (kinds: readonly Kind[]) => kinds.every(({ name }) => name === "color");
const isShade = (value: unknown) => isColor(value) && value.every((part = 0) => part >= 0 && part <= 1);

export function tintAt(shape: Kind | undefined, path: Path, data: unknown): Tint | undefined {
  const at = shapeAt(shape, path);
  if (!at) {
    if (!path.length) return;
    const found = gather(data, path, 9).filter(known);
    return found.length && found.every(isShade) ? { type: "color", lists: 0 } : undefined;
  }
  return tintOf(at, path);
}

function tintOf(at: Kind, path: Path): Tint | undefined {
  let lists = -path.filter(step => step === true).length;
  while (at.items && at.type !== "vector") [at, lists] = [at.items, lists + 1];
  return isTint(kindsOf(at)) ? { type: "color", lists } : undefined;
}

export function given(shape: Kind | undefined, pick: Picked): Picked {
  const at = shapeAt(shape, pick.path);
  return at ? { ...pick, ...(tintOf(at, pick.path) ?? { type: "any", lists: 0 }) } : pick;
}

export function shapeOf(shape: Kind | undefined, pick: Picked) {
  const known = shapeAt(shape, pick.path);
  if (known) return known;
  let out: Kind = types[pick.type];
  for (let i = depth(pick); i > 0; i--) out = array(out);
  return out;
}

function odd(value: unknown, type: Type, lists: number): string | null {
  if (!known(value)) return null;
  if (lists) {
    if (!Array.isArray(value)) return labels[typeof value] + ", not a list";
    for (const item of value.slice(0, 200)) {
      const wrong = odd(item, type, lists - 1);
      if (wrong) return wrong;
    }
    return null;
  }
  return fits(value, type) ? null : `${Array.isArray(value) ? "a list" : labels[typeof value]}, not ${labels[type]}`;
}

export function trouble(data: unknown, { path, type, lists }: Found) {
  const found = gather(data, path, 200);
  if (found.length && found.every(value => value === undefined)) return "Not in the data";
  for (const value of found) {
    const wrong = odd(value, type, lists);
    if (wrong) return wrong[0].toUpperCase() + wrong.slice(1);
  }
  return null;
}

export function measure(value: unknown, names?: number) {
  if (Array.isArray(value)) {
    const first = value.find(known), count = isRecord(first) ? names ?? Object.keys(first).length : 0;
    return count ? `${value.length} × ${count}` : plural(value.length, "item");
  }
  if (isRecord(value)) return plural(Object.keys(value).length, "name");
  const text = words(value);
  return (text.length > 24 ? text.slice(0, 24) + "…" : text || "“”").toWellFormed();
}

const holds = (value: unknown) => Array.isArray(value) && value.some(item => isRecord(item) || Array.isArray(item));

interface Seen { readonly place: Path; readonly path: Path; readonly steps?: readonly string[]; readonly count?: number }
export function look(data: unknown, place: Path): Seen {
  const path = [...place];
  let found: unknown[] = [];
  const search = () => (found = gather(data, path, 40).filter(known)).length;
  while (!search() && path.length) path.pop();
  while (path.at(-1) === true) path.pop();
  const seen = { place: [...path], path };
  while (search() && found.some(holds)) path.push(true);
  const records = found.filter(isRecord), lists = found.filter(value => Array.isArray(value));
  if (records.length) return { ...seen, steps: inOrder([...new Set(records.flatMap(record => Object.keys(record)))]) };
  return lists.length ? { ...seen, count: Math.max(...lists.map(({ length }) => length)) } : seen;
}
