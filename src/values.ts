import { distinct, kindsOf, literal, memo, meshOf, oneOf, plural, shades } from "../libraries/core/internal.ts";
import type { Kind, Literal, Shape, Table, Word } from "../libraries/core/index.ts";
import type { About, Buffers, Columnar, Config, Draft, Layout, List, Memory, Packed, Results, Shared, Step, Strip, Way } from "./types.ts";

type Extra = "refuse" | "keep" | "input";
interface Past { readonly memory: Memory; readonly brought: Results }
interface Above { readonly value: object; readonly above: Above | null; functions?: boolean }
type Keep = boolean | Step["media"];

export default (api: Shared) => {
  "use strict";
  const { clocks, core: { any, array, boolean, number, points, sound, string, struct, texture, vector }, lists, explain, Retold, Refused, make, isSound, fromRecord, locate, weaver } = api;
  const { LONG, own, owned, dictionary } = lists;

  function fail(path: string, message: string): never {
    throw new Refused(`${path}: ${message}`);
  }

  const trace = (error: unknown) => explain(error, locate);
  const reason = (error?: (string | null)) => error?.split("\n    at ", 1)[0] ?? null;
  const strictly = ({ id }: { readonly id: string }, error: unknown) => new Retold((error instanceof Retold && error.by || id) + ": " + trace(error));

  function isScalar(value: unknown): value is Literal {
    return value === null || typeof value === "string" || typeof value === "boolean" || Number.isFinite(value);
  }

  function atKey<T>(from: Table<T> | null | undefined, key: string) {
    return from && Object.hasOwn(from, key) ? from[key] : undefined;
  }

  function emptyOutputs(outputs: Table<unknown>): Results {
    const values = dictionary();
    for (const key of Object.keys(outputs)) values[key] = null;
    return Object.freeze(values);
  }

  function portioned(outputs: Table<unknown>, value: Results): Results {
    const names = Object.keys(outputs);
    if (sameValue(names, Object.keys(value))) return value;
    const kept = dictionary();
    for (const name of names) kept[name] = atKey(value, name) ?? null;
    return Object.freeze(kept);
  }

  function plain(value: unknown, path: string): asserts value is Record<string, unknown> {
    const prototype = value !== null && typeof value === "object" ? Object.getPrototypeOf(value) : undefined;
    if (prototype !== Object.prototype && prototype !== null) {
      if (path === "answer") {
        if (value instanceof Promise) {
          value.catch(() => {});
          throw new Retold("execute gave back a promise. Write async in front of it.");
        }
        if (Object.prototype.toString.call(value) === "[object Generator]") throw new Retold("execute gave back a generator. Write async in front of it.");
      }
      fail(path, "expected a plain object" + (value === undefined ? ". Did you forget to return it?" : ""));
    }
  }

  function record<T>(value: T, path: string, known: symbol = lists.source): T & Record<string, unknown> {
    plain(value, path);
    for (const key of Reflect.ownKeys(value)) {
      if (key === lists.source || key === known) continue;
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
    const made = dictionary<T>();
    for (const [name, value] of Object.entries<V>(record(obj, path))) made[name] = transform(value, `${path}.${name}`);
    return made;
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

  const closures = new WeakSet<object>(), settled = new WeakSet<object>();
  function snapshot<T>(value: T, path: string, lasts?: Keep, previous?: unknown, above?: Above | null): T;
  function snapshot(value: unknown, path: string, lasts: Keep = false, previous?: unknown, above: Above | null = null): unknown {
    if (isScalar(value)) return value === 0 ? 0 : value;
    if (value === undefined) fail(path, "has no value");
    if (typeof value === "number") fail(path, "expected a finite number, got " + value);
    if (typeof lasts === "object" && (typeof value === "function" || closures.has(value as object))) {
      lasts.makes = true;
      for (let up = above; up && !up.functions; up = up.above) up.functions = true;
      return value;
    }
    if (typeof value === "function") fail(path, "unexpected function. Did you mean " + value.name + "()?");
    if (typeof value !== "object") fail(path, "expected plain data, got " + typeof value);
    if (value instanceof Print || settled.has(value) || lists.isTable(value) || lasts && (owned.has(value) || bulk(value))) return value;
    if (lasts && lists.isTyped(value)) return bytes(value);
    for (let up = above; up; up = up.above) if (up.value === value) fail(path, "recursive reference");
    const here: Above = { value, above };
    let copy: object;
    if (Array.isArray(value)) {
      const old = Array.isArray(previous) ? previous : undefined;
      let next: unknown[] | undefined, i = 0;
      for (const item of value) {
        const was = old?.[i];
        const part = isScalar(item) ? item === 0 ? 0 : item : snapshot(item, path + "[" + i + "]", lasts, was, here);
        if (next) next.push(part);
        else if (part !== was) {
          next = old ? old.slice(0, i) : [];
          next.push(part);
        }
        i++;
      }
      copy = next ?? (old ? old.length === i ? old : old.slice(0, i) : []);
    } else {
      const kind = Object.getPrototypeOf(value)?.constructor;
      if (kind && kind !== Object) fail(path, "expected plain data, got " + (kind.name || "a class"));
      plain(value, path);
      if (lasts && lists.sourceOf(value)) return mediaMatches(texture(), value, path, false);
      const old = previous && Object.getPrototypeOf(previous) === null ? previous as Results : undefined;
      const keys = Object.keys(value), before = old && Object.keys(old);
      let next: Record<string, unknown> | undefined = before?.length === keys.length ? undefined : dictionary();
      for (let i = 0; i < keys.length; i++) {
        const key = keys[i], item = value[key], was = atKey(old, key);
        const part = isScalar(item) ? item === 0 ? 0 : item : snapshot(item, path + "." + key, lasts, was, here);
        if (!next) {
          if (key === before?.[i] && part === was && key !== "edit") continue;
          next = dictionary();
          for (let j = 0; j < i; j++) next[keys[j]] = old![keys[j]];
        }
        next[key] = part;
      }
      copy = next ?? old!;
    }
    if (here.functions) {
      closures.add(copy);
      return Object.freeze(copy);
    }
    return lasts ? own(copy) : copy;
  }

  function sameValue(a: unknown, b: unknown): boolean {
    if (a === b || Object.is(a, b)) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    if (!sameValue(lists.extraOf(a), lists.extraOf(b))) return false;
    if (Array.isArray(a) || lists.isPacked(a) || Array.isArray(b) || lists.isPacked(b)) {
      const first = lists.supplied(a), second = lists.supplied(b);
      if (first !== second) return false;
    }
    if (lists.isPacked(a) || lists.isPacked(b)) return lists.equal(a, b);
    if (Array.isArray(a)) {
      return Array.isArray(b) && a.length === b.length && a.every((v, i) => sameValue(v, b[i]));
    }
    if (Array.isArray(b)) return false;
    if (lists.isTyped(a) || lists.isTyped(b)) return lists.isTyped(a) && lists.isTyped(b) && a.constructor === b.constructor && a.length === b.length && a.every((n, i) => Object.is(n, b[i]));
    if (lists.isTable(a) || lists.isTable(b)) return false;
    if (buffers.has(a) || buffers.has(b) || lists.sourceOf(a) !== lists.sourceOf(b)) return false;
    const mine = a as Table<unknown>, theirs = b as Table<unknown>, keys = Object.keys(mine);
    return keys.length === Object.keys(theirs).length &&
      keys.every((key) => Object.hasOwn(theirs, key) && sameValue(mine[key], theirs[key]));
  }

  const sameValues = (a: readonly unknown[], b: readonly unknown[]) => a.every((value, i) => sameValue(value, b[i]));

  function same(now: unknown, prior: unknown) {
    if (now === prior || prior === null || typeof now !== "object" || now === null) return now;
    if (sameValue(now, prior)) return prior;
    return lists.isPacked(now) && now.held.length > 1 ? lists.adopt(now, prior) : now;
  }
  function kept(value: Results, prior: Results | null | undefined) {
    if (!prior || value === prior) return value;
    let copy: Record<string, unknown> | undefined;
    for (const name in value) {
      const item = same(value[name], atKey(prior, name));
      if (item !== value[name]) (copy ??= dictionary(value))[name] = item;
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
      if (item === null || typeof item !== "object" || kind.type === "vector" || mediaIn(item, false) === "texture" || isSound(item)) return [];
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
    const info = about.get(value);
    if (info) return "texture" in info ? info.texture.width + " × " + info.texture.height : plural(info.vertices / 3, "triangle");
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

  function summary(value: unknown, kind?: Kind) {
    const named = value !== null && typeof value === "object" ? recordOf(kind, value) : undefined;
    const record = named && named.name;
    const text = record ? [record, wireValue(value)].filter(Boolean).join(" · ") : wireValue(value, kind);
    return text.replace(/\s+/g, " ").slice(0, 160).toWellFormed() || kind?.name || "Empty record";
  }

  const bulk = (value: unknown) => buffers.has(value) || lists.isPacked(value) || lists.isTable(value);
  const buffers = new WeakMap() as Buffers, about = new WeakMap() as About;

  const sentenceOf = (label: string, kind: Kind, value: unknown, way = "") => {
    const words = misfit(label, kind, value);
    return new Refused(words[0].toUpperCase() + words.slice(1) + way);
  };

  function sentence(name: string): string {
    const words = (name === "in" ? "input" : name === "out" ? "output" : null) ??
      name.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[_\s-]+/g, " ").trim().toLowerCase();
    return words.charAt(0).toUpperCase() + words.slice(1);
  }

  const images = new WeakMap<object, object>(), meshes = new WeakMap<object, Map<string, object>>();
  function mediaMatches(spec: Kind, given: unknown, path: string, exact: boolean) {
    let value = given;
    const extra = spec.mesh && lists.extraOf(given);
    if (!buffers.has(value) || extra && spec.mesh && Object.keys(spec.mesh).some(name => Object.hasOwn(extra, name))) {
      const source = given as object;
      if (spec.type === "texture") {
        value = images.get(source) ?? fromRecord(spec, given, path);
        images.set(source, value as object);
      } else {
        const told = lists.isTable(source) ? lists.short(source).points : null;
        for (const name in told && spec.mesh) if (!Object.hasOwn(told!, name)) fail(path, "missing mesh attribute " + name);
        const fields = JSON.stringify(spec.mesh), made = meshes.get(source) ?? new Map<string, object>();
        const prior = about.get(source);
        value = made.get(fields) ?? fromRecord(prior && "mesh" in prior ? { ...spec, mesh: { ...prior.mesh, ...spec.mesh } } : spec, given, path);
        made.set(fields, value as object);
        meshes.set(source, made);
      }
      if (exact) exactKeys(lists.extraOf(value) ?? {}, [], path);
    }
    const info = about.get(value as object);
    if (!info || !(spec.type in info)) fail(path, "expected a " + (spec.type === "mesh" ? "mesh" : "picture"));
    if (spec.mesh) for (const name in spec.mesh) {
      const { type, length } = spec.mesh[name];
      const actual = ("mesh" in info ? info.mesh[name] : undefined) ?? fail(path, "missing mesh attribute " + name);
      if (type !== actual.type || length !== actual.length) fail(path, "incompatible attribute " + name);
    }
    return value;
  }

  function hint({ name, fields }: Kind) {
    if (name === "stroke" && fields?.paint) return ". Use drawings.from() to fill in the defaults.";
    const key = name === "camera" ? "lens" : name === "material" ? "tint" : name === "light" ? "intensity" : name === "object" ? "geometry" : undefined;
    return key && fields?.[key] ? `. Use ${name}s.from() to fill in the defaults.` : "";
  }
  function checkedRecord(kind: Kind & { readonly word?: Word }, fields: Table<Kind>, given: unknown, path: string, extra: Extra): Results {
    plain(given, path);
    const value = lists.sourceOf(given) ? mediaMatches(texture(), given, path, false) as Results : given;
    const checked = dictionary();
    let same = owned.has(value) && Object.getPrototypeOf(value) === null;
    for (const name in fields) {
      const spec = fields[name], item = Object.hasOwn(value, name) ? value[name] : undefined;
      if (item === undefined) {
        if (spec.optional) continue;
        fail(path, "missing " + name + hint(kind));
      }
      const field = spec.optional ?? spec, at = path + "." + name;
      if (kind.name === "gradient" && name === "stops" && field.items?.length === 5 && Array.isArray(item)) {
        const short = item.findIndex(stop => Array.isArray(stop) && stop.length === 4);
        if (short >= 0) fail(`${at}[${short}]`, colorHint);
      }
      const fit = name === "layers" && (kind.word ?? kind.type) === "drawing" ? checkedList(field, item, at, extra, true) : checkedField(field, item, at, extra);
      checked[name] = fit;
      same &&= Object.is(fit, item);
    }
    for (const name of Object.keys(value)) if (!Object.hasOwn(fields, name)) {
      if (extra === "refuse") fail(path, "unexpected " + name);
      if (!same) checked[name] = snapshot(value[name], path + "." + name, true);
    }
    if (extra === "refuse" && Object.hasOwn(value, "data") && !Object.hasOwn(fields, "data")) fail(path, "unexpected data");
    return same ? value : own(checked);
  }

  const loosely = (value: Literal) => value === null ? literal(null) : typeof value === "boolean" ? boolean() : typeof value === "string" ? string() : number();
  function valueShape(value: unknown): Kind {
    if (isSound(value)) return sound();
    if (value === null || typeof value !== "object") return literal(value as Literal);
    const info = about.get(value);
    if (info) return "mesh" in info ? meshOf(info.mesh) : texture();
    if (lists.isTable(value)) return points(lists.short(value).points, undefined, value.length);
    const parts = lists.asVector(value);
    if (parts) return vector(parts.length);
    if (lists.isPacked(value)) return shapeIn(value);
    if (lists.isTyped(value)) return lists.isColumn(value) ? array(number(), value.length) : any();
    if (value instanceof Print) return any();
    if (!Array.isArray(value)) return struct(mapRecord(value as Table<unknown>, "value", valueShape));
    const kinds = value.map(item => isScalar(item) ? loosely(item) : valueShape(item)), [first = any()] = kinds;
    return array(kinds.every(kind => sameValue(kind, first)) ? first : any(), value.length);
  }

  const matches = ({ type }: Kind, value: unknown) => typeof value === type && (type !== "number" || Number.isFinite(value));

  const parts: Table<readonly string[]> = { sound: ["samples", "rate"], texture: ["width", "height", "data"], mesh: ["position"], points: ["length"] };
  function alike(spec: Kind, value: object): boolean {
    if (spec.union) return spec.union.some(member => alike(member, value));
    if (isColor(spec) && Array.isArray(value) && value.length === 3) return true;
    return spec.type === "any" || (Array.isArray(value) ? !!spec.items && (spec.length === undefined || spec.length === value.length) : !!spec.fields || !!spec.items?.fields && Object.hasOwn(value, "length") || !!parts[spec.type]?.every(name => Object.hasOwn(value, name) || name === "data" && !!lists.sourceOf(value)));
  }
  function inColumns(spec: Kind, value: unknown, path: string) {
    if (value === null || typeof value !== "object" || Array.isArray(value) || !Object.hasOwn(value, "length") || bulk(value) || ArrayBuffer.isView(value)) return value;
    return spec.items?.fields ? fromRecord(spec, value, path) : value;
  }

  function mediaIn(value: unknown, deep = true): "texture" | "mesh" | "points" | "sound" | undefined {
    if (!value || typeof value !== "object") return;
    if (buffers.has(value)) return "texture" in about.get(value) ? "texture" : "mesh";
    if (lists.sourceOf(value)) return "texture";
    if (lists.isTable(value)) return "points";
    if (isSound(value)) return "sound";
    if (!deep || lists.isTyped(value) || lists.isPacked(value)) return;
    for (const item of Array.isArray(value) ? value : Object.values(value)) {
      const found = mediaIn(item);
      if (found) return found;
    }
  }

  const single: readonly string[] = ["number", "string", "boolean", "sound", "any"];
  const types = new Map<string, Kind>(), known = new WeakMap<object, Kind>();
  function common(spec: Kind): Kind {
    if ((spec.type as string) === "one") return any();
    if (spec.type === "address") return string();
    const key = JSON.stringify(spec);
    let type = types.get(key);
    if (!type) {
      const { fields, items, optional, union } = spec;
      type = Object.freeze({
        ...spec, ...fields && { fields: mapRecord(fields, "fields", common) }, ...items && { items: common(items) }, ...optional && { optional: common(optional) },
        ...union && { union: union.map(common) },
      });
      if (types.size >= 1000) types.clear();
      types.set(key, type);
    }
    return type;
  }

  const named = memo((kind: Kind) => lists.freezeTree(naming(kind)));
  function naming({ word, spread, ...kind }: Kind & { readonly word?: Word; readonly spread?: readonly [Kind, number] }): Kind {
    if (spread) {
      let [source, depth] = spread;
      while (depth--) source = oneOf(distinct(kindsOf(source).map(list => list.items!)));
      return named(source);
    }
    const { type, name, items, optional, fields, mesh, union } = kind;
    return {
      ...kind, type: word ?? (type === "vector" && name === "color" ? "color" : type),
      ...items && { items: named(items) }, ...optional && { optional: named(optional) },
      ...fields && { fields: mapRecord(fields, "fields", named) }, ...mesh && { mesh: mapRecord(mesh, "mesh", named) },
      ...union && { union: union.map(named) },
    };
  }

  function checkedValue(spec: Kind, value: unknown, path: string, extra: Extra = "keep"): unknown {
    if (value === 0) value = 0;
    if (matches(spec, value) || extra !== "refuse" && known.get(value as object) === spec) return value;
    if (spec.type === "sound") {
      if (!isSound(value)) fail(path, "expected a sound with interleaved left and right samples in a Float32Array and a positive whole rate");
      return passed(spec, snapshot(value, path, true));
    }
    if (spec.type === "any") {
      if (bulk(value) || lists.isNested(value)) return value;
      return snapshot(value, path, true);
    }
    if (single.includes(spec.type))
      fail(path, `expected ${spec.type}, got ${value === null ? "nothing" : typeof value === "number" ? value : typeof value}`);
    if (spec.type === "texture" || spec.type === "mesh") return mediaMatches(spec, value, path, extra === "refuse");
    if (Object.hasOwn(spec, "literal")) {
      if (value !== spec.literal) fail(path, "expected literal " + JSON.stringify(spec.literal));
      return value;
    }
    if (spec.union) return choice(spec, value, path, extra).made;
    if (spec.fields) return passed(spec, checkedRecord(spec, spec.fields, value, path, extra));
    const given = inColumns(spec, value, path);
    if (!lists.isTable(given)) return checkedList(spec, given, path, extra);
    const list = lists.tableOf(given), stays = spec.type === "points", checked = checkedList(spec, stays ? list : lists.open(list), path, extra) as List;
    return !stays ? checked : checked === list ? given : lists.table(checked);
  }

  function checkedField(spec: Kind, item: unknown, path: string, extra: Extra) {
    const value = checkedValue(spec, item, path, extra);
    return tabled(spec) && !lists.isTable(value) ? hand(spec, value) : value;
  }

  const isColor = (kind: Kind) => kind.type === "color" || kind.type === "vector" && kind.name === "color";
  const colorHint = "a color needs four numbers, red, green, blue and alpha. Use 1 for opaque.";
  function checkedList(spec: Kind, given: unknown, path: string, extra: Extra, skipGaps = false) {
    const value = lists.isColumn(given) ? Array.from(given) : given;
    if (!Array.isArray(value) && !lists.isPacked(value)) fail(path, "expected an array");
    const { length }: { readonly length: number } = value, { items = any() } = spec;
    let list: readonly unknown[];
    if (isColor(spec) && length === 3) {
      const color = shades.from(lists.open(value));
      if (color) return passed(spec, own(color));
    }
    if (spec.length !== undefined && length !== spec.length)
      fail(path, `expected length ${spec.length}, got ${length}`);
    const gaps = spec.type !== "vector" && spec.type !== "color";
    if (lists.isPacked(value)) {
      if (!gaps && value.holed) fail(path, "expected numbers without gaps");
      const strict = value.rows || valued(items), made = strict && relaid(spec, value);
      if (made) return passed(spec, made);
      if (!value.rows && !(value.far && counted(items))) {
        const samples = value.kinds(), checked = samples.map(([i, item]) => checkedValue(items, item, `${path}[${i}]`, extra));
        if (!strict && !bulk(checked[0])) {
          if (extra !== "input" && !colored(items) || checked.every((item, i) => sameValue(item, samples[i][1]))) return value;
          const widened = lists.opaque(value, checked[0]);
          if (widened) return passed(spec, widened);
        }
      }
      list = value.open();
    } else list = value;
    const copy: unknown[] = [];
    let same = owned.has(list);
    for (let i = 0; i < length; i++) {
      const item = list[i];
      if (item === null && skipGaps) { same = false; continue; }
      if (item === undefined && !Object.hasOwn(list, i)) fail(`${path}[${i}]`, "missing array item");
      const checked = item === 0 && items.type === "number" ? 0 : matches(items, item) || gaps && item === null ? item
        : checkedField(items, item, `${path}[${i}]`, extra);
      same &&= Object.is(checked, item);
      copy.push(checked);
    }
    return passed(spec, same ? list : lists.named(lists.seal(copy), lists.extraOf(value)));
  }

  const bytes = (value: NodeJS.TypedArray) => own(value instanceof Uint8Array ? new Uint8Array(value) : value.slice());
  function readOnce(value: unknown, seen?: Map<object, object>): unknown {
    if (!value || typeof value !== "object" || owned.has(value) || bulk(value) || closures.has(value)) return value;
    const prior = seen?.get(value);
    if (prior) return prior;
    if (lists.isTyped(value)) {
      const made = bytes(value);
      seen?.set(value, made);
      return made;
    }
    if (!Array.isArray(value) && !lists.isRecord(value) && !lists.sourceOf(value)) return value;
    return fieldsOf(value, seen);
  }

  function answerOf(value: unknown) {
    if (!value || typeof value !== "object" || Array.isArray(value)) return value;
    plain(value, "answer");
    const copy = dictionary();
    let seen: Map<object, object> | undefined;
    for (const key of Object.keys(value)) {
      const item = value[key];
      if (item !== undefined) copy[key] = item && typeof item === "object" && !owned.has(item) ? readOnce(item, seen ??= new Map([[value, copy]])) : item;
    }
    return copy;
  }

  function fieldsOf(value: object, seen?: Map<object, object>) {
    const copy = (Array.isArray(value) ? value.slice() : dictionary(value)) as Record<string, unknown>;
    seen?.set(value, copy);
    if (Array.isArray(copy) && copy.length >= LONG && copy.every(isScalar)) return copy;
    for (const key in copy) {
      const item = copy[key];
      if (item === undefined && !Array.isArray(copy)) delete copy[key];
      else if (item && typeof item === "object" && !owned.has(item)) {
        if (!seen) seen = new Map([[value, copy]]);
        copy[key] = readOnce(item, seen);
      }
    }
    return copy;
  }

  function choice({ union = [] }: Kind, value: unknown, path: string, extra: Extra = "keep"): { readonly member: Kind; readonly made: unknown } {
    const sure = union.find(member => matches(member, value) || Object.hasOwn(member, "literal") && member.literal === value);
    if (sure) return { member: sure, made: value };
    const given = value !== null && typeof value === "object" && !bulk(value) ? value : null;
    const near = given ? union.filter(member => alike(member, given)) : [];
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

  function having(test: (kind: Kind) => boolean) {
    const known = new WeakMap<Shape, boolean>();
    return function holds(spec: Kind): boolean {
      if (test(spec)) return true;
      let found = known.get(spec);
      if (found === undefined)
        known.set(spec, found = (spec.union ?? (spec.fields ? Object.values(spec.fields) : [spec.optional ?? spec.items])).some(part => part && holds(part)));
      return found;
    };
  }
  const valued = having(kind => kind.literal != null), counted = having(kind => typeof kind.literal === "number"), colored = having(isColor);

  const { rowsOf, rowsLike } = make.rows({ core: api.core, weaver, dictionary, whole: bulk, list: (x): x is readonly unknown[] => Array.isArray(x) && !lists.extraOf(x), isRecord: lists.isRecord, sameValue });
  function* rowsIn(spec: Kind, list: readonly unknown[]): Generator<Layout | null> {
    if (spec.type === "any") yield* [rowsLike(list), rowsOf(spec)];
    for (const part of spec.union ?? (spec.optional ? [spec.optional] : [])) yield* rowsIn(part, list);
    if (spec.items && spec.type !== "points") yield* spec.items.type === "any" ? rowsIn(spec.items, list) : [rowsOf(spec.items)];
  }

  function relaid({ items, type }: Kind, value: Packed) {
    if (value.rows && items?.type === "any") return value;
    const layout = !items || type === "points" ? null : rowsOf(items);
    return layout && (layout === value.layout ? value : lists.again(value, layout));
  }

  function mayBeLong(spec: Kind): boolean {
    if (spec.type === "any") return true;
    if (spec.union) return spec.union.some(mayBeLong);
    if (spec.optional) return mayBeLong(spec.optional);
    return !!spec.items && (spec.length === undefined || spec.length >= LONG || mayBeLong(spec.items));
  }

  const tabled = (spec?: Kind): boolean => !!(spec?.type === "points" || spec?.union?.some(tabled));
  const holdsKind = (spec: Kind, kind: Kind): boolean => spec.union ? spec.union.some(part => holdsKind(part, kind)) : spec.optional ? holdsKind(spec.optional, kind)
    : spec.items && kind.items ? spec.length === undefined || spec.length === kind.length : spec.type === kind.type;
  const tables = memo(() => new WeakMap<object, Columnar | null>());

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
      const made = lists.table(value, Object.fromEntries(names.map(name => [name, widthOf(fields[name])]))), { points, columns } = lists.short(made);
      if (names.every(name => points[name] ? holdsKind(fields[name], points[name]) || points[name].type === "any" && holdsEach(fields[name], columns[name]) : fields[name].optional))
        return made;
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
    if (value === null || typeof value !== "object" || !tabled(spec)) return lists.open(value);
    const cache = tables(spec);
    let made = cache.get(value);
    if (made === undefined) cache.set(value, made = tableFor(spec, value));
    if (!made && spec.type === "points") throw new Refused("Every item needs the same kind of values");
    return made ?? lists.open(value);
  }

  const longPorts = (specs: Table<Kind>) => Object.keys(specs).filter(name => mayBeLong(specs[name]));

  const memberOf = (key: string) => (name: string) => name.startsWith(key) && /^(0|[1-9][0-9]*)$/.test(name.slice(key.length)) && Number(name.slice(key.length)) <= 0xffffffff;

  function bundler(names: Table<readonly string[]>) {
    const groups = Object.entries(names), owned = new Set(groups.flatMap(([, members]) => members));
    if (!groups.length) return (values: Results) => values;
    return (values: Results, last?: Results | null) => {
      const whole = dictionary();
      if (owned.size < Object.keys(values).length) for (const name in values) if (!owned.has(name)) whole[name] = values[name];
      for (const [key, members] of groups) {
        const now = dictionary(), old = atKey(last, key) as Results | undefined;
        for (const name of members) now[name] = values[name];
        whole[key] = old && members.length === Object.keys(old).length && members.every(name => old[name] === now[name]) ? old : Object.freeze(now);
      }
      return whole;
    };
  }

  function passed(spec: Kind, value: object) {
    known.set(value, spec);
    return value;
  }

  function checkedOutputs(outputs: Table<Kind>, answer: unknown, old?: Memory | null, draft?: Draft, media?: Step["media"]): Results {
    const columns = draft?.columns;
    if (answer === undefined) {
      if (media && Object.keys(outputs).length) {
        media.remembers = true;
        if (old && draft && !draft.outer) draft.retention = "held";
      }
      if (!columns) return old?.outputs ?? emptyOutputs(outputs);
    } else if (answer === null) {
      if (!columns) return emptyOutputs(outputs);
    } else {
      if (typeof answer !== "object" || Array.isArray(answer)) fail("answer", `expected names with values, such as { ${Object.keys(outputs)[0] ?? "name"}: … }`);
      if (!draft) plain(answer, "answer");
    }
    const given = answer as Results | null | undefined, value: Record<string, unknown> = columns ?? dictionary();
    let retained = false, fresh = false;
    for (const name in outputs) {
      const item = given === null ? null : atKey(given, name);
      if (item === undefined && media) media.remembers = true;
      if (media?.remembers && old && draft && !draft.outer && given !== null && (item === undefined || item === draft.recalled)) retained = true;
      else fresh = true;
      const checked = fitting(outputs[name], item, name, old);
      if (columns) columns[name][draft.at!] = checked;
      else value[name] = checked;
    }
    if (retained) draft!.retention = fresh ? "mixed" : "held";
    return value;
  }

  function fitting(spec: Kind, given: unknown, name: string, old: Memory | null | undefined, extra: Extra = "keep"): unknown {
    if (given === undefined) return atKey(old?.outputs, name) ?? null;
    if (given === null || matches(spec, given)) return given === 0 ? 0 : given;
    const kind = spec.optional ?? spec, path = "outputs." + name;
    const value = lists.stored(given) ?? given;
    if (known.get(value as object) === kind) return value;
    if (kind.type === "array" && (value instanceof Float64Array || Array.isArray(value)) && (kind.length === undefined || kind.length === value.length)) {
      const packed = lists.scalarColumn(value, kind.items?.type);
      if (packed) return passed(kind, packed);
    }
    const sent = inColumns(kind, value, path);
    const checked = checkedValue(kind, lists.isTable(sent) ? lists.tableOf(sent) : sent, path, extra);
    if (!Array.isArray(checked) && !lists.isPacked(checked)) return checked;
    const fit = Array.isArray(checked) && checked.length >= LONG && lists.pack(checked, list => rowsIn(spec, list)) || checked;
    if (lists.isTable(sent) && (extra !== "input" || fit === lists.tableOf(sent))) lists.tell(fit, sent);
    return passed(kind, fit);
  }

  function received(spec: Kind, value: unknown, name: string) {
    return colored(spec) ? fitting(spec, value, name, null, "input") : value;
  }

  function shapeIn(value: unknown, exact = false): Kind {
    if (value === null || typeof value !== "object" || isSound(value) || lists.isTable(value) || lists.isTyped(value)) return exact || value === null || typeof value === "object" ? valueShape(value) : loosely(value as Literal);
    if (buffers.has(value)) return "mesh" in about.get(value) ? meshOf({}) : texture();
    if (!Array.isArray(value) && !lists.isPacked(value)) return struct(mapRecord(value as Table<unknown>, "value", any));
    const kinds = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i)).filter(item => item !== null).map(item => shapeIn(item)), [items = any()] = kinds;
    return array(kinds.every(kind => sameValue(kind, items)) ? items : any(), value.length);
  }

  const inWords = (kind: Kind) => "\ue000" + JSON.stringify({ one: kind }) + "\ue001";
  function misfit(label: string, spec: Kind, value: unknown): string {
    const wrong = (type: Kind, item: unknown) => {
      try { return checkedValue(type, item, label) === undefined; } catch { return true; }
    };
    const parts = spec.fields ?? spec.mesh, within = (spec.fields ? value : (about.get(value as object) as { readonly mesh?: object } | undefined)?.mesh) as Table<unknown> | null | undefined;
    if (parts && within && typeof within === "object" && !Array.isArray(within)) {
      const missing = Object.keys(parts).find(key => !parts[key].optional && !Object.hasOwn(within, key));
      if (missing) return `${label} needs “${missing}”, but it is missing` + (hint(spec) || ".");
      const bad = spec.fields && Object.keys(parts).find(key => Object.hasOwn(within, key) && wrong(parts[key].optional ?? parts[key], within[key]));
      if (bad) return misfit(`“${bad}” in ${label}`, parts[bad].optional ?? parts[bad], within[bad]);
    }
    if (Array.isArray(value) && kindsOf(spec).some(kind => kind.type === "vector" && kind.length === value.length || isColor(kind) && value.length === 3)) {
      const missing = value.indexOf(null);
      if (missing >= 0) return `Item ${missing} of ${label} is empty.`;
      if (value.length === 3 && kindsOf(spec).some(isColor)) return label + ": " + colorHint;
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
      return checkedValue(spec, form, name, colored(spec) ? "input" : "keep");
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
  interface Range { readonly min: number; readonly max: number }
  const free: Range = { min: -Infinity, max: Infinity };
  const holds = new WeakMap<Kind, Hold | null>(), cleared = new WeakMap<object, string>();
  function holdOf(kind: Kind): Hold | null {
    let hold = holds.get(kind);
    if (hold === undefined) holds.set(kind, hold = holding(kind));
    return hold;
  }
  function rangeOf(kinds: readonly Kind[]): Range | null {
    const ranges = kinds.flatMap(kind => kindsOf(kind.optional ?? kind)).map(({ type, min = -Infinity, max = Infinity }) => type === "number" || type === "vector" ? { min, max } : null);
    return ranges.every(range => sameValue(range, ranges[0])) ? ranges[0] ?? null : null;
  }
  function holding(kind: Kind): Hold | null {
    const { items, optional, union = [], fields = {} } = kind, range = rangeOf([kind]);
    if (range) {
      const { min, max } = range, hold: Hold = n => typeof n === "number" ? Math.min(max, Math.max(min, n)) : n;
      return min > -Infinity || max < Infinity ? once(value => typeof value === "object" ? heldEach(value, hold) : hold(value)) : null;
    }
    if (optional) return holdOf(optional);
    if (items) {
      const hold = holdOf(items);
      return hold && once(value => {
        const list = lists.isTable(value) ? lists.tableOf(value) : value, held = lists.isPacked(list) && heldApart(items, list) || heldEach(list, hold);
        return held === list ? value : list === value ? held : lists.table(held as List);
      });
    }
    if (union.some(holdOf)) return once(value => {
      try {
        const { member, made } = choice(kind, value, "", "keep");
        return holdOf(member)?.(made) ?? made;
      } catch (error) {
        if (!(error instanceof TypeError)) throw error;
        return value;
      }
    });
    const parts = Object.entries(fields).flatMap(([name, kind]) => {
      const hold = holdOf(kind);
      return hold ? [[name, hold] as const] : [];
    });
    return !parts.length ? null : once(value => {
      if (typeof value !== "object" || Array.isArray(value) || bulk(value)) return value;
      const old = value as Table<unknown>, now = parts.filter(([name]) => Object.hasOwn(old, name)).map(([name, hold]) => [name, hold(old[name])] as const).filter(([name, now]) => !Object.is(now, old[name]));
      return now.length ? own(Object.assign(dictionary(old), Object.fromEntries(now))) : value;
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
    return now.every((item, i) => Object.is(item, list[i])) ? value : lists.named(lists.gather(now), lists.extraOf(value));
  }
  function heldApart(items: Kind, list: Packed) {
    const { rows, layout, held, far } = list, kinds = kindsOf(items), records = kinds.filter(({ fields }) => fields), [{ fields = {} } = any()] = records;
    if (rows || !layout.bare && records.length !== 1) return null;
    const ranges = layout.bare ? [rangeOf(kinds.filter(({ fields }) => !fields))] : layout.fields.map(([name]) => Object.hasOwn(fields, name ?? "") && holdOf(fields[name ?? ""]) ? rangeOf([fields[name ?? ""]]) : free);
    if (held.every((column, i) => clears(column, ranges[i]))) return list;
    if (!far || layout.loose || ranges.includes(null)) return null;
    return lists.swapped(list, held.map((column, i) => {
      const { min, max } = ranges[i] ?? free;
      if (clears(column, ranges[i])) return column;
      return lists.isFar(column) ? column.within([min, max]) : (column as Float64Array).map(n => Math.min(max, Math.max(min, n)));
    }));
  }
  function clears(column: Strip, range: Range | null | undefined) {
    if (!range) return false;
    const { min, max } = range, key = min + " " + max;
    if (min === -Infinity && max === Infinity || cleared.get(column) === key) return true;
    if (lists.isFar(column)) return !!column.range && column.range[0] >= min && column.range[1] <= max;
    for (const n of column as Iterable<unknown>) if (typeof n === "number" && (n < min || n > max && n !== Infinity)) return false;
    cleared.set(column, key);
    return true;
  }
  class Reading {
    readonly marks = dictionary<number>();
    readonly heard?: (name: string) => void;
    readonly #size: number;
    #round = 0;
    #last = 0;
    #count = 0;
    row?: { read: Record<string, Uint8Array>; count: number; index: number; timed?: Uint8Array };
    constructor(names: Iterable<string>, heard?: (name: string) => void) {
      for (const name of names) this.marks[name] = -1;
      this.#size = this.names.length;
      this.heard = heard;
    }
    get names() { return Object.keys(this.marks); }
    get read() { return this.names.filter(name => !this.idle(name)); }
    get partial() { return this.#count < this.#size; }
    get settled() { return this.#last === this.#round; }
    begin() {
      this.#round += 2;
      this.#count = 0;
    }
    end(counts: boolean) {
      this.row = undefined;
      if (counts) this.#last = this.#round;
      else this.#count = this.read.length;
    }
    #mark(name: string, earlier = false) {
      const mark = this.marks[name];
      if (!(mark < this.#round)) {
        if (!earlier && mark === this.#round + 1) this.marks[name] = this.#round;
        return false;
      }
      this.marks[name] = earlier ? this.#round + 1 : this.#round;
      this.#count++;
      return true;
    }
    current(name: string) { return this.marks[name] === this.#last; }
    note(name: string, earlier = false) {
      const row = this.row;
      if (row) {
        const seen = row.read[name];
        if (seen) {
          if (!earlier || !seen[row.index]) seen[row.index] = earlier ? 2 : 1;
          return;
        }
        if (this.marks[name] === undefined) return;
        (row.read[name] = new Uint8Array(row.count))[row.index] = earlier ? 2 : 1;
      }
      if (this.#mark(name, earlier)) this.heard?.(name);
    }
    take(names: Iterable<string>) {
      this.begin();
      for (const name of names) this.#mark(name);
      this.end(true);
    }
    all() {
      for (const name of this.names) this.note(name);
      const row = this.row;
      if (row) (row.read[""] ??= new Uint8Array(row.count))[row.index] = 1;
    }
    idle(name: string) { return this.marks[name] < this.#last; }
    fits(was: Config, now: Config) { return Object.keys({ ...was, ...now }).every(name => this.idle(name) || sameValue(was[name], now[name])); }
  }

  const spoiled = () => fail("inputs", "a node must not change what it gets. Change a copy, such as [...list]");

  const nobody = {};
  class Handed<T extends object = Results> {
    readonly #view: Results = new Proxy({}, this);
    #current?: T;
    readonly #note: (name: string, target: T, value?: unknown) => void;
    readonly #give: (value: object, name: string) => unknown;
    constructor(note: (name: string, target: T, value?: unknown) => void = () => {}, give: (value: object, name: string) => unknown = value => value) {
      this.#note = note;
      this.#give = give;
    }
    open(value: T) {
      this.#current = value;
      return this.#view;
    }
    close() { this.#current = undefined; }
    get current() {
      clocks.available();
      return this.#current ?? clocks.closed();
    }
    find(target: T, name: string): unknown { return atKey(target as Results, name); }
    names(target: T) { return Object.keys(target); }
    get(_: object, name: string | symbol) {
      const target = this.current;
      if (typeof name === "symbol") return undefined;
      const value = this.find(target, name);
      this.#note(name, target, value);
      return value !== null && typeof value === "object" ? this.#give(value, name) : value;
    }
    has(_: object, name: string | symbol) {
      const target = this.current;
      return typeof name === "string" && this.names(target).includes(name);
    }
    ownKeys() {
      const target = this.current, names = this.names(target);
      for (const name of names) this.#note(name, target);
      return names;
    }
    getOwnPropertyDescriptor(_: object, name: string | symbol) {
      const target = this.current;
      return typeof name === "string" && this.names(target).includes(name) ? { value: this.get(target, name), enumerable: true, configurable: true } : undefined;
    }
    getPrototypeOf() { return Object.getPrototypeOf(this.current); }
    isExtensible() { return !!this.current; }
    set() { return spoiled(); }
    defineProperty() { return spoiled(); }
    deleteProperty() { return spoiled(); }
    preventExtensions() { return spoiled(); }
    setPrototypeOf() { return spoiled(); }
  }
  class Recalled extends Handed<Past> {
    readonly #open: (inputs: Results) => Results;
    readonly #outputs: Table<Kind>;
    constructor(outputs: Table<Kind>, note: (name: string, target: Past, value?: unknown) => void, give: (value: object, name: string) => unknown, open: (inputs: Results) => Results) {
      super(note, give);
      this.#open = open;
      this.#outputs = outputs;
    }
    override find({ memory }: Past, name: string) {
      if (Object.hasOwn(this.#outputs, name)) return atKey(memory.outputs, name);
      const state = memory.state;
      return state && Object.hasOwn(state, name) ? (state as Results)[name] : atKey(this.#open(memory.inputs), name);
    }
    override names({ memory: { state, outputs, inputs } }: Past) { return [...new Set([this.#open(inputs), outputs, state ?? nobody].flatMap(Object.keys))]; }
  }

  const portsOf = ({ wants }: { readonly wants: Table<Kind> }, inputs: Results): Results => Object.fromEntries(Object.entries(inputs).filter(([name]) => Object.hasOwn(wants, name)));

  const limited = (kind: Kind, value: unknown) => holdOf(kind)?.(value) ?? value;
  function supplied(kind: Kind, value: unknown, name: string) {
    if (value != null && colored(kind)) try {
      value = checkedValue(kind.optional ?? kind, value, name, "input");
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
    }
    return limited(kind, value);
  }

  return {
    atKey, limited, supplied, colored, Reading, Handed, Recalled, portsOf, sameValues, buffers, about, extent, fail, trace, reason, strictly, emptyOutputs, portioned, plain, record, exactKeys, mapRecord, Print,
    answerOf, readOnce, closures, settled, snapshot, sentenceOf, sentence, valueShape, common, named, inWords, checkedValue, rowsOf, tabled, flat, widthOf, roomOf, hand, longPorts, memberOf, bundler,
    checkedOutputs, received, admit, arriving, kept, sameValue, bulk, wireValue, summary, mediaIn,
  };
};
