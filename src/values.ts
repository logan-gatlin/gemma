import { kindsOf, memo, plural } from "../libraries/core/internal.ts";
import type { Kind, Literal, Shape, Table, Word } from "../libraries/core/index.ts";
import type { Buffers, Columnar, Config, Layout, List, Loose, Packed, Results, Shared, Step, Strip, Way } from "./types.ts";

type Extra = "refuse" | "drop" | "keep";
interface Above { readonly value: object; readonly above: Above | null }

export default (api: Shared) => {
  "use strict";
  const { core: { any, array, boolean, literal, mesh, number, sound, string, struct, texture, vector }, lists, explain, Retold, Refused, make, isSound, locate, weaver } = api;
  const { LONG } = lists;

  function fail(path: string, message: string): never {
    throw new Refused(`${path}: ${message}`);
  }

  const trace = (error: unknown) => explain(error, locate);
  const reason = (error?: (string | null)) => error?.split("\n    at ", 1)[0] ?? null;
  const strictly = ({ id }: { readonly id: string }, error: unknown) => new Retold(id + ": " + trace(error));

  function isScalar(value: unknown): value is Literal {
    return value === null || typeof value === "string" || typeof value === "boolean" || Number.isFinite(value);
  }

  function put(object: Record<string, unknown>, key: string, value: unknown) {
    if (key !== "__proto__") object[key] = value;
    else Object.defineProperty(object, key, { value, writable: true, enumerable: true, configurable: true });
  }

  function emptyOutputs(outputs: Table<unknown>): Results {
    const values: Record<string, unknown> = {};
    for (const key of Object.keys(outputs)) put(values, key, null);
    return Object.freeze(values);
  }

  function portioned(outputs: Table<unknown>, value: Results): Results {
    const names = Object.keys(outputs);
    return sameValue(names, Object.keys(value)) ? value : Object.freeze(Object.fromEntries(names.map(name => [name, value[name] ?? null])));
  }

  function plain(value: unknown, path: string): asserts value is Record<string, unknown> {
    const prototype = value !== null && typeof value === "object" ? Object.getPrototypeOf(value) : undefined;
    if (prototype !== Object.prototype && prototype !== null) {
      fail(path, "expected a plain object" + (value === undefined ? ". Did you forget to return it?" : ""));
    }
  }

  function record<T>(value: T, path: string): T & Record<string, unknown> {
    plain(value, path);
    for (const key of Reflect.ownKeys(value)) {
      const prop = Object.getOwnPropertyDescriptor(value, key);
      if (typeof key !== "string" || !key.trim() || !prop?.enumerable || !("value" in prop)) {
        fail(path, `expected a named data property, got ${String(key)}`);
      }
    }
    return value;
  }

  function exactKeys(obj: object, required: readonly string[], path: string) {
    for (const key of required) {
      if (!Object.hasOwn(obj, key)) fail(path, `missing ${key}`);
    }
    const allowed = new Set(required);
    for (const key of Object.keys(obj)) {
      if (!allowed.has(key)) fail(path, `unexpected ${key}`);
    }
  }

  function mapRecord<V, T>(obj: Table<V>, path: string, transform: (value: V, path: string) => T): Record<string, T> {
    return Object.fromEntries(
      Object.entries<V>(record(obj, path)).map(([name, value]) => [
        name,
        transform(value, `${path}.${name}`),
      ]),
    );
  }

  function extent(n: unknown, path: string, min = 0, max = 0xffffffff) {
    if (typeof n !== "number" || !Number.isInteger(n) || n < min || n > max) fail(path, "invalid dimension " + n);
    return n;
  }

  class Print {
    readonly bytes: Uint8Array;
    readonly number?: number;
    constructor(bytes: Uint8Array, number?: number) {
      this.bytes = bytes;
      this.number = number;
      Object.freeze(this);
    }
    toJSON() { return String(this.number ?? Bun.hash(this.bytes)); }
  }

  const settled = new WeakSet(), MARKED = 16;
  let counted = 0;

  function isSettled(value: object, depth = 0): boolean {
    if (settled.has(value) || whole(value)) {
      counted += MARKED;
      return true;
    }
    if (!Object.isFrozen(value) || depth > 64) return false;
    const list = Array.isArray(value);
    if (!list && (Object.getPrototypeOf(value)?.constructor ?? Object) !== Object) return false;
    const items: readonly unknown[] = list ? value : Object.values(value);
    counted += items.length;
    for (const item of items)
      if (isScalar(item) ? Object.is(item, -0) : typeof item !== "object" || item === null || !isSettled(item, depth + 1)) return false;
    return true;
  }

  function snapshot<T>(value: T, path: string, lasts?: boolean): T;
  function snapshot(value: unknown, path: string, lasts?: boolean, above?: Above | null): unknown;
  function snapshot(value: unknown, path: string, lasts = false, above: Above | null = null) {
    if (isScalar(value)) return value === 0 ? 0 : value;
    if (value === undefined) fail(path, "has no value");
    if (typeof value === "number") fail(path, "expected a finite number, got " + value);
    if (typeof value === "function") fail(path, "unexpected function. Did you mean " + value.name + "()?");
    if (typeof value !== "object") fail(path, "expected plain data, got " + typeof value);
    if (value instanceof Print || lists.isTable(value)) return value;
    const before = counted, done = lasts && isSettled(value);
    let copy: object = value;
    if (!done) {
      counted = before;
      for (let up = above; up; up = up.above) if (up.value === value) fail(path, "recursive reference");
      const here: Above = { value, above };
      if (Array.isArray(value)) {
        const list: unknown[] = copy = [];
        for (const item of value)
          list.push(item === 0 ? 0 : isScalar(item) ? item : snapshot(item, path + "[" + list.length + "]", lasts, here));
        counted += list.length;
        if (lists.isHoled(value)) lists.mark(list);
      } else {
        const kind = Object.getPrototypeOf(value)?.constructor;
        if (kind && kind !== Object) fail(path, "expected plain data, got " + (kind.name || "a class"));
        plain(value, path);
        const made: Record<string, unknown> = copy = { ...value }, keys = Object.keys(made);
        if (Reflect.ownKeys(value).length > keys.length) record(value, path);
        for (const key of keys) {
          const item = made[key];
          if (item === 0 ? Object.is(item, -0) : !isScalar(item)) put(made, key, item === 0 ? 0 : snapshot(item, path + "." + key, lasts, here));
        }
        counted += keys.length;
      }
      if (lasts) Object.freeze(copy);
    }
    if (lasts && counted - before >= MARKED) settled.add(copy);
    return copy;
  }

  function sameValue(a: unknown, b: unknown): boolean {
    if (a === b || Object.is(a, b)) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    if (lists.isPacked(a) || lists.isPacked(b)) return lists.equal(a, b);
    if (Array.isArray(a)) {
      return Array.isArray(b) && a.length === b.length && a.every((v, i) => sameValue(v, b[i]));
    }
    if (Array.isArray(b)) return false;
    if (lists.isTable(a) && lists.isTable(b)) return sameValue(lists.tableOf(a), lists.tableOf(b));
    if ("resourceId" in a || "resourceId" in b) {
      if (buffers.has(a) || buffers.has(b))
        return buffers.has(a) && buffers.has(b) && a.resourceId === b.resourceId;
    }
    const mine = a as Table<unknown>, theirs = b as Table<unknown>, keys = Object.keys(mine);
    return keys.length === Object.keys(theirs).length &&
      keys.every((key) => Object.hasOwn(theirs, key) && sameValue(mine[key], theirs[key]));
  }

  const sameValues = (a: readonly unknown[], b: readonly unknown[]) => a.every((value, i) => sameValue(value, b[i]));

  function kept(value: Results, prior: Results | null | undefined) {
    if (!prior || value === prior) return value;
    let copy: Record<string, unknown> | undefined;
    for (const name in value) {
      const list = lists.adopt(value[name], prior[name]);
      if (list !== value[name]) (copy ??= { ...value })[name] = list;
    }
    return copy ?? value;
  }

  const TOLD = 6;
  function countOf(value: unknown) {
    if (lists.isTable(value)) return lists.tableOf(value).length;
    if (!Array.isArray(value) && !lists.isPacked(value)) return null;
    for (let i = 0; i < value.length; i++) if (i === TOLD || !isScalar(lists.at(value, i))) return value.length;
    return value.length ? null : 0;
  }

  function recordOf(kind: Kind | undefined, value: object): Kind | undefined {
    const { optional, union, fields } = kind ?? {};
    if (optional) return recordOf(optional, value);
    if (union) return union.map(member => recordOf(member, value)).find(Boolean);
    return fields && Object.keys(value).every(name => Object.hasOwn(fields, name)) ? kind : undefined;
  }

  function sizesIn(value: object, { fields = {} }: Kind): readonly string[] {
    return Object.entries(value).flatMap(([name, item]): string | readonly string[] => {
      const kind = fields[name].optional ?? fields[name];
      if (item === null || typeof item !== "object" || kind.type === "vector" || item.texture || isSound(item)) return [];
      if (buffers.has(item)) return wireValue(item);
      const count = countOf(item), record = count === null && recordOf(kind, item);
      if (record) return sizesIn(item, record);
      const listed = [kind, ...kind.union ?? []].find(member => member.items?.name);
      return count ? plural(count, listed?.items?.name ?? sentence(name).toLowerCase().replace(/s$/, "")) : [];
    });
  }

  function wireValue(value: unknown, kind?: Kind, inside = false): string {
    if (value === undefined) return "Unavailable";
    if (value === null) return inside ? "—" : "Nothing";
    if (typeof value === "string") {
      const text = inside ? value.slice(0, 200).trim().replace(/\s+/g, " ") : value;
      return `“${text.length > 120 ? text.slice(0, 120).toWellFormed() + "…" : text}”`;
    }
    if (typeof value === "number") return value.toLocaleString("en", { maximumSignificantDigits: 6, useGrouping: false });
    if (typeof value !== "object") return String(value);
    if (isSound(value)) return "Sound";
    if (buffers.has(value)) return "texture" in value ? value.texture.width + " × " + value.texture.height : plural(value.vertices / 3, "triangle");
    const count = countOf(value);
    if (count !== null) return plural(count, "item");
    if (Array.isArray(value) || lists.isPacked(value)) return Array.from({ length: value.length }, (_, i) => wireValue(lists.at(value, i))).join(", ");
    const record = recordOf(kind, value);
    if (record?.name) return sizesIn(value, record).join(", ");
    const names = Object.keys(value), part = (name: string) => {
      const item = (value as Table<unknown>)[name], called = name.slice(0, 40);
      const said = inside && item !== null && typeof item === "object" ? "" : wireValue(item, record?.fields?.[name], true);
      return said ? called + " " + said : called;
    };
    return names.slice(0, TOLD).map(part).join(", ") + (names.length > TOLD ? " …" : "");
  }

  const bulk = (value: unknown) => buffers.has(value) || lists.isPacked(value) || lists.isTable(value);
  const whole = (value: unknown) => bulk(value) || isSound(value);
  const buffers = new WeakMap() as Buffers;

  const sentenceOf = (label: string, kind: Kind, value: unknown, way = "") => {
    const words = misfit(label, kind, value);
    return new Refused(words[0].toUpperCase() + words.slice(1) + way);
  };

  function sentence(name: string): string {
    const words = (name === "in" ? "input" : name === "out" ? "output" : null) ??
      name.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[_\s-]+/g, " ").trim().toLowerCase();
    return words.charAt(0).toUpperCase() + words.slice(1);
  }

  function mediaMatches(spec: Kind, value: unknown, path: string) {
    const media = buffers.has(value) && (value as { readonly texture?: object; readonly mesh?: Table<Kind> })[spec.type as "texture" | "mesh"];
    if (!media) fail(path, "expected a " + (spec.type === "mesh" ? "mesh" : "picture"));
    for (const [name, { type, length }] of Object.entries(spec.mesh ?? {})) {
      const actual = (media as Table<Kind>)[name] ?? fail(path, "missing mesh attribute " + name);
      if (type !== actual.type || length !== actual.length) fail(path, "incompatible attribute " + name);
    }
    return value;
  }

  function simple(fields: Table<Kind>, value: object) {
    const prototype = Object.getPrototypeOf(value), checked: Record<string, unknown> = {}, items = value as Table<unknown>;
    if (prototype !== Object.prototype && prototype !== null) return;
    for (const name in items) {
      const item = items[name], spec = fields[name];
      if (item !== null && !matches(spec, item) || spec === undefined) return;
      checked[name] = item === 0 ? 0 : item;
    }
    for (const name in fields) if (!Object.hasOwn(checked, name)) return;
    return checked;
  }

  function checkedRecord(fields: Table<Kind>, value: unknown, path: string, extra: Extra = "drop", ports = false, loose: Loose | null = null): Results {
    plain(value, path);
    const last = extra === "drop" && !ports && trimmed.get(value);
    if (last && last.fields === fields) return last.checked;
    const checked: Record<string, unknown> = {};
    let same = !ports && Object.isFrozen(value);
    for (const name in fields) {
      const spec = fields[name];
      if (!Object.hasOwn(value, name)) {
        if (spec.optional) continue;
        fail(path, "missing " + name);
      }
      const item = value[name] === 0 ? 0 : value[name];
      const fit = (ports && item === null) || matches(spec, item)
        ? item : loose && quick(loose, name, item) || checkedValue(spec.optional ?? spec, ports ? compact(item, spec) : item, path + "." + name, extra);
      if (ports && lists.isTable(item)) lists.tell(fit as List, item);
      if (loose && !loose[name] && fit !== null && typeof fit === "object" && !valued(spec)) loose[name] = lists.layoutFor(fit);
      put(checked, name, fit);
      same &&= Object.is(fit, value[name]);
    }
    if (ports || extra === "refuse") for (const name in value) if (!Object.hasOwn(fields, name)) fail(path, "unexpected " + name);
    if (ports) return checked;
    if (extra === "keep") return same ? value : Object.freeze({ ...value, ...checked });
    const names = Object.keys(checked), given = Object.keys(value);
    if (same && given.length === names.length && names.every((name, i) => name === given[i])) return value;
    if (same) trimmed.set(value, { fields, checked });
    return Object.freeze(checked);
  }

  const loosely = (value: Literal) => value === null ? literal(null) : typeof value === "boolean" ? boolean() : typeof value === "string" ? string() : number();
  function valueShape(value: unknown): Kind {
    if (isSound(value)) return sound();
    if (value === null || typeof value !== "object") return literal(value as Literal);
    if (buffers.has(value)) return "mesh" in value ? mesh(value.mesh) : texture();
    if (!Array.isArray(value)) return struct(mapRecord(value as Table<unknown>, "value", valueShape));
    const kinds = value.map(item => isScalar(item) ? loosely(item) : valueShape(item)), [first = any()] = kinds;
    return value.length > 1 && value.length < 5 && value.every(Number.isFinite) ? vector(value.length) : array(kinds.every(kind => sameValue(kind, first)) ? first : any(), value.length);
  }

  const matches = ({ type }: Kind, value: unknown) => type === "sound" ? isSound(value) : typeof value === type && (type !== "number" || Number.isFinite(value));

  function alike(spec: Kind, value: object): boolean {
    if (spec.union) return spec.union.some(member => alike(member, value));
    return spec.type === "any" || (Array.isArray(value) ? !!spec.items && (spec.length === undefined || spec.length === value.length) : !!spec.fields);
  }

  const single: readonly string[] = ["number", "string", "boolean", "sound", "any"];
  const types = new Map<string, Kind>(), known = new WeakMap<object, Kind>(), taken = new WeakMap<object, Kind>(), trimmed = new WeakMap<object, { readonly fields: Table<Kind>; readonly checked: Results }>(), lasting = Symbol("lasting");
  const scalars = new WeakMap<object, string>(), lasts = (spec: Kind) => (spec as { readonly [lasting]?: boolean })[lasting];
  function common(spec: Kind): Kind {
    if ((spec.type as string) === "one") return any();
    if (spec.type === "address") return string();
    const key = JSON.stringify(spec);
    let type = types.get(key);
    if (!type) {
      const { fields, items, optional, union } = spec, inner = fields ? Object.values(fields) : [items];
      type = Object.freeze({
        ...spec, ...fields && { fields: mapRecord(fields, "fields", common) }, ...items && { items: common(items) }, ...optional && { optional: common(optional) },
        ...union && { union: union.map(common) }, [lasting]: inner.some(item => item && !single.includes(item.type)),
      });
      if (types.size >= 1000) types.clear();
      types.set(key, type);
    }
    return type;
  }

  const tint = (kinds: readonly Kind[]) => ({ type: "color", union: kinds }) as unknown as Kind;
  const named = memo((kind: Kind) => lists.freezeTree(naming(kind)));
  function naming({ word, ...kind }: Kind & { readonly word?: Word }): Kind {
    const { type, name, items, optional, fields, union } = kind;
    if (type === "vector") return name === "color" ? tint([kind]) : kind;
    if (!union) return { ...kind, ...word && { type: word }, ...items && { items: named(items) }, ...optional && { optional: named(optional) }, ...fields && { fields: mapRecord(fields, "fields", named) } };
    const { colors = [], others = [] } = Object.groupBy(union, kind => named(kind).type === "color" ? "colors" : "others"), kinds = [...colors.length ? [tint(colors)] : [], ...others.map(named)];
    return kinds.length === 1 ? kinds[0] : { ...kind, type: kinds.every(({ literal }) => literal != null) ? "choice" : "union", union: kinds };
  }

  function checkedValue(spec: Kind, value: unknown, path: string, extra: Extra = "drop"): unknown {
    if (value === 0) value = 0;
    if (matches(spec, value) || lasts(spec) && (known.get(value as object) === spec || extra === "keep" && taken.get(value as object) === spec)) return value;
    if (spec.type === "any") {
      if (whole(value) || lists.isHoled(value) || lists.isNested(value)) return value;
      return snapshot(value, path, true);
    }
    if (single.includes(spec.type))
      fail(path, `expected ${spec.type}, got ${value === null ? "nothing" : typeof value === "number" ? value : typeof value}`);
    if (spec.type === "texture" || spec.type === "mesh") return mediaMatches(spec, value, path);
    if (Object.hasOwn(spec, "literal")) {
      if (value !== spec.literal) fail(path, "expected literal " + JSON.stringify(spec.literal));
      return value;
    }
    if (spec.union) return choice(spec, value, path, extra).made;
    if (spec.fields) return passed(spec, checkedRecord(spec.fields, value, path, extra), extra);
    const few = scalarsOf(spec, value);
    if (few) return few;
    if (lists.isTable(value)) {
      const list = lists.tableOf(value), checked = checkedValue(spec, list, path, extra) as List;
      return checked === list ? value : lists.table(checked);
    }
    if (!Array.isArray(value) && !lists.isPacked(value)) fail(path, "expected an array");
    const { length }: { readonly length: number } = value, { items = any() } = spec;
    let list: readonly unknown[];
    if (spec.length !== undefined && length !== spec.length)
      fail(path, `expected length ${spec.length}, got ${length}`);
    if (lists.isPacked(value)) {
      const strict = value.rows || valued(items), made = strict && fitting(spec, value, extra === "drop");
      if (made) return passed(spec, made, extra);
      if (!value.rows && !(strict && value.far)) {
        const [checked] = value.kinds().map(([i, item]) => checkedValue(items, item, `${path}[${i}]`, extra));
        if (!strict) return value.layout.bare || extra === "keep" ? value : value.only(Object.keys(checked as object));
      }
      list = value.open();
    } else list = value;
    const long = length >= LONG && single.includes(items.type) && items.type !== "any";
    if (long && scalars.get(list) === items.type) return list;
    const copy: unknown[] = [];
    let marked = lists.isHoled(list), same = true;
    const holed = marked;
    for (let i = 0; i < length; i++) {
      const item = list[i];
      if (item === undefined && !Object.hasOwn(list, i)) fail(`${path}[${i}]`, "missing array item");
      const sure = items.fields && known.get(item as object) === items ? item : scalarsOf(items, item);
      if (sure) {
        same &&= sure === item;
        copy.push(sure);
        continue;
      }
      const checked = item === 0 && items.type === "number" ? 0 : matches(items, item) || holed && item === null ? item
        : checkedValue(items, item, `${path}[${i}]`, extra);
      if (checked === null || lists.isHoled(checked) || lists.isPacked(checked) || lists.isNested(checked)) marked = true;
      same &&= Object.is(checked, item);
      copy.push(checked);
    }
    const checked = marked ? lists.seal(copy) : same && Object.isFrozen(list) ? list : Object.freeze(copy);
    if (long) scalars.set(checked, items.type);
    return passed(spec, checked, extra);
  }

  function choice({ union = [] }: Kind, value: unknown, path: string, extra: Extra = "drop"): { readonly member: Kind; readonly made: unknown } {
    const last = known.get(value as object), sure = union.find(member => member === last || matches(member, value) || Object.hasOwn(member, "literal") && member.literal === value);
    if (sure) return { member: sure, made: value };
    const near = value !== null && typeof value === "object" && !whole(value) ? union.filter(member => alike(member, value)) : [];
    if (near.length === 1) return { member: near[0], made: checkedValue(near[0], value, path, extra) };
    const failures = new Map<Kind, string>();
    for (const way of new Set<Extra>(["refuse", extra])) for (const member of near.length ? near : union) try {
      return { member, made: checkedValue(member, value, path, way) };
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      failures.set(member, error.message.replace(path + ": ", ""));
    }
    if (union.every(member => Object.hasOwn(member, "literal"))) {
      const words = union.map(member => JSON.stringify(member.literal)), last = words.pop();
      fail(path, `expected ${words.length ? words.join(", ") + " or " : ""}${last}, got ${value === null ? "nothing" : typeof value === "object" ? "object" : JSON.stringify(value)}`);
    }
    return fail(path, "no union member matched (" + [...failures.values()].join(" | ") + ")");
  }

  function scalarsOf({ items, length }: Shape, value: unknown): readonly unknown[] | null {
    if (!items || !flat.includes(items.type) || !Array.isArray(value)) return null;
    const count = value.length;
    if (count >= LONG || length !== undefined && length !== count) return null;
    for (let i = 0; i < count; i++) {
      const item = value[i];
      if (typeof item !== items.type || items.type === "number" && (item * 0 !== 0 || Object.is(item, -0))) return null;
    }
    return Object.isFrozen(value) ? value : Object.freeze([...value]);
  }

  const numeric = new WeakMap<Shape, boolean>();
  function valued(spec: Kind): boolean {
    if (Object.hasOwn(spec, "literal")) return spec.literal !== null;
    let known = numeric.get(spec);
    if (known === undefined)
      numeric.set(spec, known = (spec.union ?? (spec.fields ? Object.values(spec.fields) : [spec.optional ?? spec.items])).some(part => part && valued(part)));
    return known;
  }

  const { rowsOf, rowsLike } = make.rows({ core: api.core, weaver, whole: (value: unknown) => whole(value), isMarked: lists.isMarked });
  function* rowsIn(spec: Kind, list: readonly unknown[]): Generator<Layout | null> {
    if (spec.type === "any") yield* [rowsLike(list), rowsOf(spec)];
    for (const part of spec.union ?? (spec.optional ? [spec.optional] : [])) yield* rowsIn(part, list);
    if (spec.items && spec.type !== "points") yield* spec.items.type === "any" ? rowsIn(spec.items, list) : [rowsOf(spec.items)];
  }

  function fitting({ items, type }: Kind, value: Packed, wide: boolean) {
    if (value.rows && items?.type === "any") return value;
    const layout = !items || type === "points" ? null : rowsOf(items);
    return layout && (layout === value.layout ? value : lists.again(value, layout, wide));
  }

  const empties = (spec: Kind): boolean => spec.type === "any" || spec.literal === null || !!spec.union?.some(empties);
  const mayMiss = (spec: Kind): boolean => spec.union ? spec.union.some(mayMiss) : !!spec.items && empties(spec.items);
  const compact = (value: unknown, spec: Kind) => ArrayBuffer.isView(value) ? value instanceof DataView ? value : lists.numbers(value as Float64Array) ?? Array.from(value as Float64Array)
    : Array.isArray(value) ? value.length >= LONG && lists.pack(value, mayMiss(spec) || undefined, list => rowsIn(spec, list)) || value : lists.isTable(value) ? lists.tableOf(value) : value;

  const quick = (loose: Loose, name: string, item: unknown) => item !== null && typeof item === "object" && loose[name]?.copy(item);

  function mayBeLong(spec: Kind): boolean {
    if (spec.type === "any") return true;
    if (spec.union) return spec.union.some(mayBeLong);
    if (spec.optional) return mayBeLong(spec.optional);
    return !!spec.items && (spec.length === undefined || spec.length >= LONG || mayBeLong(spec.items));
  }

  const tabled = (spec?: Kind): boolean => !!(spec?.type === "points" || spec?.union?.some(tabled));
  const holdsKind = (spec: Kind, kind: Kind): boolean => spec.union ? spec.union.some(part => holdsKind(part, kind)) : spec.optional ? holdsKind(spec.optional, kind)
    : spec.items && kind.items ? spec.length === undefined || spec.length === kind.length : spec.type === kind.type;
  const handed = new WeakMap<object, { readonly spec: Kind; readonly made: Columnar | null }>();

  function tableFor(spec: Kind, value: object) {
    for (const member of spec.union ?? [spec]) try {
      if (member.type !== "points") {
        checkedValue(member, value, "", "keep");
        return null;
      }
      const fields = member.items?.fields ?? {}, names = Object.keys(fields);
      if (!lists.isPacked(value) && !Array.isArray(value)) continue;
      const rows = lists.isPacked(value) ? value.rows : value;
      if (rows ? rows.some(item => item !== null && (typeof item !== "object" || Array.isArray(item))) : lists.isPacked(value) && value.layout.bare) continue;
      const { points, columns } = lists.table(value, Object.fromEntries(names.map(name => [name, widthOf(fields[name])])));
      if (names.every(name => points[name] ? holdsKind(fields[name], points[name]) || points[name].type === "any" && holdsEach(fields[name], columns[name]) : fields[name].optional))
        return lists.table(value);
    } catch { continue; }
    return null;
  }

  const holdsEach = (spec: Kind, column: object) => (lists.dataOf(column) as readonly unknown[]).every(x => x === undefined || checkedValue(spec, x, "", "keep") !== undefined);

  const flat: readonly string[] = ["number", "string", "boolean"];
  function widthOf(spec: Kind): number {
    const inner = spec.optional ?? spec.union?.[0];
    return inner ? widthOf(inner) : spec.items ? spec.length ?? 1 : -flat.indexOf(spec.type);
  }
  const roomOf = (spec: Kind) => Math.max(1, widthOf(spec));

  function hand(spec: Kind, value: unknown) {
    if (value === null || typeof value !== "object" || !tabled(spec)) return lists.lend(value);
    let known = handed.get(value);
    if (!known || known.spec !== spec) handed.set(value, known = { spec, made: tableFor(spec, value) });
    if (!known.made && spec.type === "points") throw new Refused("Every item needs the same kind of values");
    return known.made ?? lists.lend(value);
  }

  const longPorts = (specs: Table<Kind>) => Object.keys(specs).filter(name => mayBeLong(specs[name]));

  const memberOf = (key: string) => (name: string) => name.startsWith(key) && /^(0|[1-9][0-9]*)$/.test(name.slice(key.length)) && Number(name.slice(key.length)) <= 0xffffffff;

  function bundler(names: Table<readonly string[]>) {
    const groups = Object.keys(names), members = Object.values(names), owned = new Set(members.flat());
    if (!groups.length) return (values: Results) => values;
    return (values: Results) => {
      const whole: Record<string, unknown> = {};
      if (owned.size < Object.keys(values).length) for (const name in values) if (!owned.has(name)) whole[name] = values[name];
      for (let i = 0; i < groups.length; i++) {
        const from = members[i], list: unknown[] = whole[groups[i]] = [];
        for (let k = 0; k < from.length; k++) list.push(values[from[k]]);
      }
      return Object.freeze(whole);
    };
  }

  function passed(spec: Kind, value: object, extra: Extra) {
    if (lasts(spec)) (extra === "keep" ? taken : known).set(value, spec);
    return value;
  }

  function checkedOutputs(outputs: Table<Kind>, value: unknown, loose?: Loose): Results {
    if (value === null) return emptyOutputs(outputs);
    if (value === undefined)
      fail("outputs", "execute returned undefined. Did you forget to return a value?");
    if (typeof (value as Partial<Promise<unknown>>).then === "function")
      fail("outputs", "expected a plain object, not a promise. Declare async execute() to run it in the background");
    if (typeof value !== "object" || Array.isArray(value)) {
      const names = Object.keys(outputs);
      const example = names.map(name => JSON.stringify(name) + ": value").join(", ");
      fail("outputs", "execute must return named outputs. Try return {" + example + "}");
    }
    try {
      return loose && simple(outputs, value) || checkedRecord(outputs, value, "outputs", "drop", true, loose);
    } catch (error) {
      for (const name in outputs) {
        const [first, ...outer] = holeIn(outputs[name], (value as Results)[name])?.reverse() ?? [];
        if (first !== undefined) throw new Refused(`Item ${first} of ${outer.map(i => `item ${i} of `).join("")}“${sentence(name)}” is empty. If that is meant, give back withGaps(list).`);
      }
      throw error;
    }
  }

  function holeIn(spec: Kind, value: unknown): number[] | undefined {
    if (spec.union) return spec.union.map(part => holeIn(part, value)).find(Boolean);
    if (!spec.items || !Array.isArray(value) || lists.isHoled(value)) return;
    const at = empties(spec.items) ? -1 : value.indexOf(null);
    if (at >= 0) return [at];
    for (const [i, item] of value.entries()) {
      const inner = holeIn(spec.items, item);
      if (inner) return [i, ...inner];
    }
  }

  function shapeIn(value: unknown, exact = false): Kind {
    if (value === null || typeof value !== "object" || isSound(value)) return exact || value === null || typeof value === "object" ? valueShape(value) : loosely(value as Literal);
    if (buffers.has(value)) return "mesh" in value ? mesh({}) : texture();
    if (!Array.isArray(value) && !lists.isPacked(value)) return struct(mapRecord(value as Table<unknown>, "value", any));
    const kinds = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i)).filter(item => item !== null).map(item => shapeIn(item)), [items = any()] = kinds;
    return array(kinds.every(kind => sameValue(kind, items)) ? items : any(), value.length);
  }

  const inWords = (kind: Kind) => "\ue000" + JSON.stringify({ one: kind }) + "\ue001";
  function misfit(label: string, spec: Kind, value: unknown): string {
    const wrong = (type: Kind, item: unknown) => {
      try { return checkedValue(type, item, label) === undefined; } catch { return true; }
    };
    const parts = spec.fields ?? spec.mesh, within = (spec.fields ? value : (value as { readonly mesh?: object } | null)?.mesh) as Table<unknown> | null | undefined;
    if (parts && within && typeof within === "object" && !Array.isArray(within)) {
      const missing = Object.keys(parts).find(key => !parts[key].optional && !Object.hasOwn(within, key));
      if (missing) return `${label} needs “${missing}”, but it is missing.`;
      const bad = spec.fields && Object.keys(parts).find(key => Object.hasOwn(within, key) && wrong(parts[key].optional ?? parts[key], within[key]));
      if (bad) return misfit(`“${bad}” in ${label}`, parts[bad].optional ?? parts[bad], within[bad]);
    }
    if (spec.items && Array.isArray(value) && (spec.length === undefined || spec.length === value.length)) {
      const { items } = spec, i = value.findIndex(item => item !== null && wrong(items, item));
      if (i >= 0) return misfit(`item ${i} of ${label}`, items, value[i]);
    }
    const exact = [spec, ...spec.union ?? []].some(type => type.literal != null);
    return `${label} needs ${inWords(spec)}, but ${inWords(shapeIn(value, exact))} arrived.`;
  }

  const ways: readonly Way[] = ["flat", "number", "text"];
  const bears = (spec: Kind, value: unknown): boolean => spec.type === "any" || matches(spec, value) || spec.literal === value || !!spec.union?.some(part => bears(part, value));
  function borne(spec: Kind, value: unknown) {
    for (const way of ways) {
      const made = lists.turn(way, value);
      if (bears(spec, made)) return made;
    }
  }
  function* forms(value: unknown) {
    yield* [value, lists.sole(value)];
    for (const way of ways) {
      const made = lists.turn(way, value);
      if (made !== value) yield* [made, lists.sole(made)];
    }
  }
  function fitted(spec: Kind, value: unknown, name: string) {
    const alone = typeof value !== "object", made = alone ? borne(spec, value) : undefined;
    if (made !== undefined) return made;
    if (single.includes(spec.type)) return checkedValue(spec, value, name);
    let refused;
    for (const form of forms(alone ? lists.sole(value) : value)) try {
      return checkedValue(spec, form, name, "keep");
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      refused ??= error;
    }
    throw refused;
  }
  function arriving({ turns, unsure, wants }: Step, name: string, value: unknown) {
    const turn = turns[name];
    if (turn) return lists.turn(turn, value);
    return unsure.has(name) && value != null && typeof value !== "object" ? borne(wants[name], value) ?? value : value;
  }

  function spreads(spec: Kind, value: unknown, name: string): boolean {
    if (!Array.isArray(value) && !lists.isPacked(value)) return false;
    const [item] = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i)).filter(item => item !== null);
    if (item === undefined) return false;
    try { return fitted(spec, item, name) !== undefined; } catch { return spreads(spec, item, name); }
  }

  function admit(step: Step, name: string, value: unknown) {
    if (value === null || !step.unsure.has(name)) return value;
    const seen = typeof value === "object" ? step.seen[name] ??= new WeakMap() : null;
    let result = seen?.get(value as object);
    if (!result) {
      try {
        result = { value: limited(step.slots[name].kind, fitted(step.wants[name], value, name)) };
      } catch (error) {
        if (!(error instanceof TypeError)) throw error;
        const way = spreads(step.wants[name], value, name) ? " A Pick in between gives it one at a time." : "";
        result = { error: sentenceOf(step.labels[name], step.wants[name], value, way) };
      }
      seen?.set(value as object, result);
    }
    if (result.error) throw result.error;
    return result.value;
  }

  type Hold = (value: unknown) => unknown;
  const holds = [new WeakMap<Kind, Hold | null>(), new WeakMap<Kind, Hold | null>()] as const, cleared = new WeakMap<object, string>();
  function holdOf(kind: Kind, own: boolean): Hold | null {
    const known = holds[own ? 1 : 0];
    let hold = known.get(kind);
    if (hold === undefined) known.set(kind, hold = holding(kind, own));
    return hold;
  }
  function rangeOf(kinds: readonly Kind[]) {
    const ranges = kinds.flatMap(kind => kindsOf(kind.optional ?? kind)).map(({ type, min = -Infinity, max = Infinity, step }) => type === "number" || type === "vector" ? { min, max, whole: step === 1 } : null);
    return ranges.every(range => sameValue(range, ranges[0])) ? ranges[0] : null;
  }
  function holding(kind: Kind, own: boolean): Hold | null {
    const { items, optional, union = [], fields = {} } = kind, range = rangeOf([kind]);
    if (range) {
      const { min, max } = range, whole = own && range.whole, hold: Hold = n => typeof n === "number" ? Math.min(max, Math.max(min, whole ? Math.round(n) : n)) : n;
      return min > -Infinity || max < Infinity || whole ? once(value => typeof value === "object" ? heldEach(value, hold) : hold(value)) : null;
    }
    if (optional) return holdOf(optional, own);
    if (items) {
      const hold = holdOf(items, own);
      return hold && once(value => {
        const list = lists.isTable(value) ? lists.tableOf(value) : value, held = !own && lists.isPacked(list) && keeps(items, list) ? list : heldEach(list, hold);
        return held === list ? value : list === value ? held : lists.table(held as List);
      });
    }
    if (union.some(member => holdOf(member, own))) return once(value => {
      try {
        const { member, made } = choice(kind, value, "", "keep");
        return holdOf(member, own)?.(made) ?? made;
      } catch (error) {
        if (!(error instanceof TypeError)) throw error;
        return value;
      }
    });
    const parts = Object.entries(fields).flatMap(([name, kind]) => {
      const hold = holdOf(kind, own);
      return hold ? [[name, hold] as const] : [];
    });
    return !parts.length ? null : once(value => {
      if (typeof value !== "object" || Array.isArray(value) || whole(value)) return value;
      const old = value as Table<unknown>, now = parts.filter(([name]) => Object.hasOwn(old, name)).map(([name, hold]) => [name, hold(old[name])] as const).filter(([name, now]) => !Object.is(now, old[name]));
      return now.length ? Object.freeze({ ...old, ...Object.fromEntries(now) }) : value;
    });
  }
  function once(hold: Hold): Hold {
    const known = new WeakMap<object, unknown>();
    return value => {
      if (value == null || typeof value !== "object") return value == null ? value : hold(value);
      let held = known.get(value);
      if (held === undefined) known.set(value, held = hold(value));
      return held;
    };
  }
  function heldEach(value: unknown, hold: Hold) {
    if (!Array.isArray(value) && !lists.isPacked(value)) return value;
    const list = lists.open(value) as readonly unknown[], now = list.map(item => hold(item));
    return now.every((item, i) => Object.is(item, list[i])) ? value : lists.gather(now);
  }
  function keeps(items: Kind, { rows, layout, held }: Packed) {
    const kinds = kindsOf(items), records = kinds.filter(({ fields }) => fields), [{ fields = {} } = any()] = records;
    if (rows) return false;
    if (layout.bare) return clears(held[0], kinds.filter(({ fields }) => !fields));
    return records.length === 1 && layout.fields.every(([name], i) => !Object.hasOwn(fields, name ?? "") || !holdOf(fields[name ?? ""], false) || clears(held[i], [fields[name ?? ""]]));
  }
  function clears(column: Strip, kinds: readonly Kind[]) {
    const { min, max } = rangeOf(kinds) ?? { min: 1, max: 0 }, key = min + " " + max;
    if (min === -Infinity && max === Infinity || column.desk || cleared.get(column) === key) return true;
    if (min > max) return false;
    for (const n of column as Iterable<unknown>) if (typeof n === "number" && (n < min || n > max && n !== Infinity)) return false;
    cleared.set(column, key);
    return true;
  }
  function reading(config: Config, heard?: (setting: string) => void) {
    const read = new Map<string, unknown>(), given: Config = {};
    let latest = config;
    for (const key of Object.keys(config)) Object.defineProperty(given, key, { configurable: true, enumerable: true, get() {
      const value = latest[key];
      read.set(key, value);
      Object.defineProperty(given, key, { value });
      heard?.(key);
      return value;
    } });
    return {
      config: Object.preventExtensions(given),
      note(key: string, value: unknown) { read.set(key, value); },
      fits: (next: Config) => read.entries().every(([key, value]) => sameValue(value, next[key])),
      follow(next: Config) { latest = next; },
    };
  }

  const limited = (kind: Kind, value: unknown, own = false) => holdOf(kind, own)?.(value) ?? value;

  return {
    limited, reading, sameValues, buffers, extent, fail, trace, reason, strictly, emptyOutputs, portioned, plain, record, exactKeys, mapRecord, Print, settled,
    snapshot, sentenceOf, sentence, valueShape, common, named, inWords, checkedValue, valued, rowsOf, empties, tabled, flat, widthOf, roomOf, hand, longPorts, memberOf, bundler,
    checkedOutputs, admit, arriving, kept, sameValue, bulk, whole, wireValue,
  };
};
