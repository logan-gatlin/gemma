import { any, array, boolean, color, instruments, members, number, plural, string, withGaps } from "@gemma/core";

const types = { number: number(), string: string(), boolean: boolean(), color: color(), any: any() };
const words = { number: "a number", string: "a text", boolean: "true or false", color: "a color", object: "a record" };
const own = Object.hasOwn, known = value => value !== null && value !== undefined;
const isColor = value => Array.isArray(value) && (value.length === 3 || value.length === 4) && value.every(Number.isFinite);
const fits = (value, type) => type === "any" || (type === "color" ? isColor(value) : typeof value === type);

export const typeNames = Object.keys(types);
export const isRecord = value => known(value) && typeof value === "object" && !Array.isArray(value) && !own(value, "resourceId");

const counts = name => String(name >>> 0) === name && name !== "4294967295";

function inOrder(names) {
  const first = names.findIndex(name => !counts(name));
  if (first < 1) return names;
  return [...names.filter(name => !counts(name)), ...names.filter(counts)];
}

const part = (value, step) => typeof step === "number" ? Array.isArray(value) ? value[step] : undefined
  : known(value) && typeof value === "object" && !Array.isArray(value) && own(value, step) ? value[step] : undefined;

function fit(value, type, lists) {
  if (lists && Array.isArray(value)) return withGaps(value.map(item => fit(item, type, lists - 1)));
  return !lists && known(value) && fits(value, type) ? value : null;
}

function take(value, path, type, lists, i = 0) {
  while (i < path.length && path[i] !== true) value = part(value, path[i++]);
  if (i === path.length) return fit(value, type, lists);
  if (!known(value)) return null;
  const items = Array.isArray(value) ? value : [value], taken = new Array(items.length);
  for (let k = 0; k < taken.length; k++) taken[k] = take(items[k], path, type, lists, i + 1);
  return withGaps(taken);
}

const depth = ({ path, lists }) => path.filter(step => step === true).length + lists;

export const pickFrom = (data, { path, type, lists }) => take(data, path, type, lists);

export function gather(value, path, most = Infinity, i = 0, found = []) {
  if (i === path.length || !known(value)) found.push(value);
  else if (path[i] !== true) gather(part(value, path[i]), path, most, i + 1, found);
  else for (const item of Array.isArray(value) ? value : [value]) {
    if (found.length >= most) break;
    gather(item, path, most, i + 1, found);
  }
  return found;
}

function merge(a, b) {
  if (!a || !b) return a ?? b;
  if (a.lists === b.lists) return { type: a.type === b.type ? a.type : a.type && b.type ? "any" : a.type ?? b.type, lists: a.lists };
  const [less, more] = a.lists < b.lists ? [a, b] : [b, a];
  return less.type ? { type: "any", lists: less.lists } : more;
}

function kindOf(value) {
  if (!Array.isArray(value)) return { type: own(types, typeof value) ? typeof value : "any", lists: 0 };
  let inner;
  for (const item of value) if (known(item)) inner = merge(inner, kindOf(item));
  return { type: inner?.type, lists: (inner?.lists ?? 0) + 1 };
}

export function typeAt(data, path, tint) {
  const { type = "any", lists } = kindOf(gather(data, path));
  return tint ?? { type, lists: lists - 1 };
}

function shapeAt(shape, path) {
  const kinds = shape === undefined || shape === "any" ? [] : members(shape.optional ?? shape);
  if (kinds.length !== 1) return;
  const [{ items, vector, fields }] = kinds, [step, ...rest] = path;
  if (!path.length) return JSON.stringify(shape).includes('"any"') ? undefined : kinds[0];
  if (typeof step === "string") return fields && own(fields, step) ? shapeAt(fields[step], rest) : undefined;
  if (items === undefined || step === true && vector) return;
  const inner = shapeAt(items, rest);
  return step === true && inner ? array(inner) : inner;
}

const isShade = value => isColor(value) && value.every(part => part >= 0 && part <= 1);

export function tintAt(shape, path, data) {
  let lists = -path.filter(step => step === true).length, at = shapeAt(shape, path);
  if (!at) {
    if (!path.length) return;
    const found = gather(data, path, 9).filter(known);
    return found.length && found.every(isShade) ? { type: "color", lists: 0 } : undefined;
  }
  while (at?.items && !at.vector) [at, lists] = [at.items, lists + 1];
  return members(at).every(({ name }) => name === "color") ? { type: "color", lists } : undefined;
}

export const given = (shape, pick) => shapeAt(shape, pick.path) ? { ...pick, type: "any", lists: 0 } : pick;

export function shapeOf(shape, pick) {
  const known = shapeAt(shape, pick.path);
  if (known) return known;
  let out = types[pick.type];
  for (let i = depth(pick); i > 0; i--) out = array(out);
  return out;
}

function odd(value, type, lists) {
  if (!known(value)) return null;
  if (lists) {
    if (!Array.isArray(value)) return words[typeof value] + ", not a list";
    for (const item of value.slice(0, 200)) {
      const wrong = odd(item, type, lists - 1);
      if (wrong) return wrong;
    }
    return null;
  }
  return fits(value, type) ? null : `${Array.isArray(value) ? "a list" : words[typeof value]}, not ${words[type]}`;
}

export function trouble(data, { path, type, lists }) {
  const found = gather(data, path, 200);
  if (found.length && found.every(value => value === undefined)) return "Not in the data";
  for (const value of found) {
    const wrong = odd(value, type, lists);
    if (wrong) return wrong[0].toUpperCase() + wrong.slice(1);
  }
  return null;
}

export function measure(value, names) {
  if (Array.isArray(value)) {
    const first = value.find(known), count = isRecord(first) ? names ?? Object.keys(first).length : 0;
    return count ? `${value.length} × ${count}` : plural(value.length, "item");
  }
  return isRecord(value) ? plural(Object.keys(value).length, "name") : instruments.caption(value, { digits: 6, letters: 24 });
}

const holds = value => Array.isArray(value) && value.some(item => isRecord(item) || Array.isArray(item));

export function look(data, place) {
  let path = [...place], found;
  const search = () => (found = gather(data, path, 40).filter(known)).length;
  while (!search() && path.length) path.pop();
  while (path.at(-1) === true) path.pop();
  const seen = { place: [...path] };
  while (search() && found.some(holds)) path.push(true);
  const records = found.filter(isRecord), lists = found.filter(Array.isArray);
  if (records.length) seen.steps = inOrder([...new Set(records.flatMap(Object.keys))]);
  else if (lists.length) seen.count = Math.max(...lists.map(({ length }) => length));
  else seen.alone = found[0] ?? null;
  return { ...seen, path };
}
