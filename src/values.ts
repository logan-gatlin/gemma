import { acceptsBuffer, branches, collection, contents, date, isCollection, native, sameContents, template, tuplePart, unfold, type Branch } from "./native.ts";
import { any, array, boolean, number, points, sound, string, struct, texture, vector, kindsOf, literal, memo, meshOf, plural, sentence, shades } from "../libraries/core/internal.ts";
import type { Kind, Literal, Shape, Table, Word } from "../libraries/core/index.ts";
import type { About, Buffers, Columnar, Config, Conversion, Layout, List, Packed, Results, Shared, Step, Strip, Way } from "./types.ts";

type Extra = "refuse" | "keep" | "input";
type Place = "port" | "field" | "layers";
interface Above { readonly value: object; readonly above: Above | null }

export default (api: Shared) => {
  "use strict";
  const { lists, explain, Retold, Refused, make, isSound, fromRecord, locate, weaver } = api;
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
    for (const key of Object.keys(outputs)) values[key] = undefined;
    return Object.freeze(values);
  }

  const fullOutputs = new WeakMap<Results, Results>();
  function portioned(outputs: Table<unknown>, value: Results): Results {
    const names = Object.keys(outputs);
    if (sameValue(names, Object.keys(value))) return value;
    const full = fullOutputs.get(value) ?? value, kept = dictionary();
    for (const name of names) kept[name] = atKey(full, name);
    fullOutputs.set(kept, full);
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

  const settled = new WeakSet<object>();
  function snapshot<T>(value: T, path: string, lasts?: boolean, previous?: unknown, above?: Above | null): T;
  function snapshot(value: unknown, path: string, lasts = false, previous?: unknown, above: Above | null = null): unknown {
    if (isScalar(value)) return value === 0 ? 0 : value;
    if (value === undefined) return value;
    if (typeof value === "number") fail(path, "expected a finite number, got " + value);
    if (typeof value === "function") fail(path, "unexpected function. Did you mean " + value.name + "()?");
    if (typeof value !== "object") fail(path, "expected plain data, got " + typeof value);
    if (value instanceof Print || settled.has(value) || lists.isTable(value) || lasts && (owned.has(value) || bulk(value))) return value;
    if (lists.isTyped(value)) return lasts ? bytes(value) : copyBytes(value);
    for (let up = above; up; up = up.above) if (up.value === value) fail(path, "recursive reference");
    const here: Above = { value, above };
    let copy: object;
    if (date(value)) copy = new Date(value.getTime());
    else if (isCollection(value)) copy = collection(value, (child, i, key) => snapshot(child, path + (key ? ".key" : "") + "[" + i + "]", lasts, undefined, here));
    else if (Array.isArray(value)) {
      const old = Array.isArray(previous) ? previous : undefined;
      let next: unknown[] | undefined, i = 0;
      for (const item of value) {
        const was = old?.[i];
        const part = isScalar(item) ? item === 0 ? 0 : item : snapshot(item, path + "[" + i + "]", lasts, was, here);
        if (next) next.push(part);
        else if (part !== was || !old || i >= old.length) {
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
    if (lists.isTyped(a) || lists.isTyped(b)) return lists.isTyped(a) && lists.isTyped(b) && a.constructor === b.constructor && a.buffer.constructor === b.buffer.constructor && a.length === b.length && a.every((n, i) => Object.is(n, b[i]));
    if (isCollection(a) || isCollection(b)) return isCollection(a) && isCollection(b) && sameContents(a, b, sameValue);
    if (date(a) || date(b)) return date(a) && date(b) && Object.is(a.getTime(), b.getTime());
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
    const full = copy && fullOutputs.get(value);
    if (copy && full) fullOutputs.set(copy, full);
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
    if (value === null) return "null";
    if (typeof value === "string") {
      const text = inside ? value.slice(0, 200).trim().replace(/\s+/g, " ") : value;
      return `“${text.length > 120 ? text.slice(0, 120).toWellFormed() + "…" : text}”`;
    }
    if (typeof value === "number") return value.toLocaleString("en", { maximumSignificantDigits: 6, useGrouping: false });
    if (typeof value !== "object") return String(value);
    if (isSound(value)) return "Sound";
    if (date(value)) return Number.isNaN(value.getTime()) ? "Invalid date" : value.toISOString();
    if (isCollection(value)) return (value instanceof Map ? "Map" : "Set") + " · " + plural(value.size, "item");
    if (lists.isTyped(value)) return value.constructor.name + " · " + plural(value.length, "item");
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
    let same = owned.has(value) && Object.getPrototypeOf(value) === null, nested = false;
    for (const name in fields) {
      const spec = fields[name], item = Object.hasOwn(value, name) ? value[name] : undefined;
      if (item === undefined) {
        if (!Object.hasOwn(value, name)) {
          if (spec.optional) continue;
          fail(path, "missing " + name + hint(kind));
        }
        if (spec.optional) {
          checked[name] = undefined;
          continue;
        }
      }
      const field = spec.optional ?? spec, at = path + "." + name;
      if (kind.name === "gradient" && name === "stops" && field.items?.length === 5 && Array.isArray(item)) {
        const short = item.findIndex(stop => Array.isArray(stop) && stop.length === 4);
        if (short >= 0) fail(`${at}[${short}]`, colorHint);
      }
      const fit = name === "layers" && (kind.word ?? kind.type) === "drawing" ? checkedList(field, item, at, extra, "layers") : checkedField(field, item, at, extra);
      checked[name] = fit;
      nested ||= lists.isPacked(fit) || lists.isNested(fit);
      same &&= Object.is(fit, item);
    }
    for (const name of Object.keys(value)) if (!Object.hasOwn(fields, name)) {
      const index = (kind as Kind & { index?: Kind }).index;
      if (index) {
        checked[name] = checkedField(index, value[name], path + "." + name, extra);
        same &&= Object.is(checked[name], value[name]);
      } else {
        if (extra === "refuse") fail(path, "unexpected " + name);
        if (!same) checked[name] = snapshot(value[name], path + "." + name, true);
      }
    }
    if (extra === "refuse" && Object.hasOwn(value, "data") && !Object.hasOwn(fields, "data")) fail(path, "unexpected data");
    const made = same ? value : own(checked);
    if (nested) lists.nested(made);
    return made;
  }

  const loosely = (value: Literal) => value === null ? literal(null) : typeof value === "boolean" ? boolean() : typeof value === "string" ? string() : number();
  function valueShape(value: unknown): Kind {
    if (value === undefined) return { type: "undefined" } as Kind;
    if (isSound(value)) return sound();
    if (value === null || typeof value !== "object") return literal(value as Literal);
    const info = about.get(value);
    if (info) return "mesh" in info ? meshOf(info.mesh) : texture();
    if (lists.isTable(value)) return points(lists.short(value).points, undefined, value.length);
    const parts = lists.asVector(value);
    if (parts) return vector(parts.length);
    if (lists.isPacked(value)) return shapeIn(value);
    if (lists.isTyped(value)) return { type: "typed", array: value.constructor.name, parts: [{ type: "buffer", shared: value.buffer instanceof SharedArrayBuffer }] } as unknown as Kind;
    if (date(value)) return { type: "date" } as unknown as Kind;
    if (isCollection(value)) return (value instanceof Map ? { type: "map", parts: [any(), any()] } : { type: "set", parts: [any()] }) as unknown as Kind;
    if (value instanceof Print) return any();
    if (!Array.isArray(value)) return struct(mapRecord(value as Table<unknown>, "value", valueShape));
    const kinds = value.map(item => isScalar(item) ? loosely(item) : valueShape(item)), [first = any()] = kinds;
    return array(kinds.every(kind => sameValue(kind, first)) ? first : any(), value.length);
  }

  const matches = ({ type }: Kind, value: unknown) => typeof value === type && (type !== "number" || Number.isFinite(value));

  const parts: Table<readonly string[]> = { sound: ["samples", "rate"], texture: ["width", "height", "data"], mesh: ["position"], points: ["length"] };
  function alike(spec: Kind, value: object): boolean {
    if (spec.union) return spec.union.some(member => alike(member, value));
    const kind = native(spec);
    if (kind.type === "recursive") return alike(unfold(spec), value);
    if (kind.type === "tuple") return Array.isArray(value);
    if (date(value) || isCollection(value) || lists.isTyped(value)) return kind.type === "date" && date(value) || kind.type === "map" && value instanceof Map || kind.type === "set" && value instanceof Set || kind.type === "typed" && lists.isTyped(value);
    if (isColor(spec) && Array.isArray(value) && value.length === 3) return true;
    return spec.type === "any" || (Array.isArray(value) ? !!spec.items && (spec.length === undefined || spec.length === value.length) : !!spec.fields || !!spec.items?.fields && Object.hasOwn(value, "length") || !!parts[spec.type]?.every(name => Object.hasOwn(value, name) || name === "data" && !!lists.sourceOf(value)));
  }
  function inColumns(spec: Kind, value: unknown, path: string) {
    if (value === null || typeof value !== "object" || Array.isArray(value) || !Object.hasOwn(value, "length") || bulk(value) || ArrayBuffer.isView(value)) return value;
    return spec.items?.fields ? fromRecord(spec, value, path) : value;
  }

  function mediaIn(value: unknown, deep = true, custom?: () => void): "texture" | "mesh" | "points" | "sound" | undefined {
    if (!value || typeof value !== "object") return;
    if (buffers.has(value)) return "texture" in about.get(value) ? "texture" : "mesh";
    if (lists.sourceOf(value)) return "texture";
    if (lists.isTable(value)) return "points";
    if (isSound(value)) return "sound";
    if (!deep) return;
    if (custom && (ArrayBuffer.isView(value) || "toJSON" in value || lists.isPacked(value))) custom();
    if (lists.isTyped(value) || lists.isPacked(value)) return;
    for (const item of contents(value)) {
      const found = mediaIn(item, true, custom);
      if (found) return found;
    }
  }

  const single: readonly string[] = ["undefined", "number", "string", "boolean", "sound", "any"];
  const types = new Map<string, Kind>(), known = new WeakMap<object, Kind>();
  function listItem(spec: Kind): Kind {
    if (spec.union?.length === 2) {
      const [a, b] = spec.union;
      const item = a.literal === null ? b : b.literal === null ? a : undefined;
      if (item) return common({ ...item, nullable: true } as Kind);
    }
    return common(spec);
  }
  function common(spec: Kind): Kind {
    if (spec.type === "address") return { ...spec, type: "string" };
    const key = JSON.stringify(spec);
    let type = types.get(key);
    if (!type) {
      const { fields, items, optional, union } = spec;
      type = Object.freeze({
        ...spec, ...branches(spec, common), ...fields && { fields: mapRecord(fields, "fields", common) }, ...items && { items: listItem(items) }, ...optional && { optional: common(optional) },
        ...union && { union: union.map(common) },
      });
      if (types.size >= 1000) types.clear();
      types.set(key, type);
    }
    return type;
  }

  const named = memo((kind: Kind) => lists.freezeTree(naming(kind)));
  function naming({ word, nullable, ...kind }: Kind & { readonly word?: Word; readonly nullable?: boolean }): Kind {
    const { type, name, items, optional, fields, mesh, union } = kind;
    return {
      ...kind, ...branches(kind, named), type: word ?? (type === "vector" && name === "color" ? "color" : type),
      ...items && { items: named(items) }, ...optional && { optional: named(optional) },
      ...fields && { fields: mapRecord(fields, "fields", named) }, ...mesh && { mesh: mapRecord(mesh, "mesh", named) },
      ...union && { union: union.map(named) },
    };
  }

  const checking = new WeakMap<Kind, WeakSet<object>>();
  function checkedValue(spec: Kind, value: unknown, path: string, extra: Extra = "keep", place: Place = "port"): unknown {
    if (value === null && (spec as Kind & { nullable?: boolean }).nullable) return null;
    if (value === 0) value = 0;
    if (matches(spec, value) || extra !== "refuse" && (place === "port" || !spec.items) && known.get(value as object) === spec) return value;
    const kind = native(spec);
    if (kind.type === "recursive") {
      const active = value !== null && typeof value === "object" ? value : null;
      if (!active) return checkedValue(unfold(spec), value, path, extra, place);
      let visiting = checking.get(spec);
      if (!visiting) checking.set(spec, visiting = new WeakSet());
      if (visiting.has(active)) fail(path, "recursive reference");
      visiting.add(active);
      try { return checkedValue(unfold(spec), value, path, extra, place); }
      finally { visiting.delete(active); }
    }
    if (kind.type === "template") {
      if (typeof value !== "string" || !template(kind, value)) fail(path, "expected text like “" + kind.texts.join("…") + "”");
      return value;
    }
    if (kind.type === "date") {
      if (!date(value)) fail(path, "expected a Date");
      return passed(spec, snapshot(value, path, true));
    }
    if (kind.type === "typed") {
      if (!lists.isTyped(value) || value.constructor.name !== kind.array) fail(path, "expected a " + kind.array);
      const shared = value.buffer instanceof SharedArrayBuffer;
      if (!kindsOf(kind.parts[0]).some(item => item.type === "any" || acceptsBuffer(item, shared)))
        fail(path, "expected a " + kind.array + " backed by " + (shared ? "an ArrayBuffer" : "a SharedArrayBuffer"));
      return passed(spec, snapshot(value, path, true));
    }
    if (kind.type === "map" || kind.type === "set") {
      if (!isCollection(value) || (value instanceof Map) !== (kind.type === "map")) fail(path, "expected a " + (kind.type === "map" ? "Map" : "Set"));
      let same = owned.has(value);
      const made = collection(value, (item, i, key) => {
        const part = kind.parts[key ? 0 : kind.parts.length - 1];
        const checked = lists.open(checkedField(part, item, path + (key ? ".key" : "") + "[" + i + "]", extra));
        same &&= Object.is(item, checked);
        return checked;
      });
      return passed(spec, same ? value : own(made));
    }
    if (kind.type === "tuple") {
      const list = lists.open(value);
      if (!Array.isArray(list)) fail(path, "expected a tuple");
      const { parts, rest } = kind;
      const min = parts.filter(part => !part.optional).length - Number(rest !== undefined);
      if (list.length < min || rest === undefined && list.length > parts.length)
        fail(path, "expected " + (rest !== undefined ? "at least " + min : min === parts.length ? min : min + " to " + parts.length) + " tuple items");
      let same = owned.has(list);
      const made = Array.from(list, (item, i) => {
        const part = tuplePart(kind, i, list.length);
        if (part.optional && item === undefined) return;
        const checked = checkedField(part.optional ?? part, item, path + "[" + i + "]", extra);
        same &&= Object.is(item, checked);
        return checked;
      });
      return passed(spec, same ? list : lists.seal(made));
    }
    if (spec.type === "sound") {
      if (!isSound(value)) fail(path, "expected a sound with interleaved left and right samples in a Float32Array and a positive whole rate");
      return passed(spec, snapshot(value, path, true));
    }
    if (spec.type === "any") {
      if (bulk(value) || lists.isNested(value)) return value;
      return snapshot(value, path, true);
    }
    if (single.includes(spec.type))
      fail(path, `expected ${spec.type}, got ${value === null ? "null" : typeof value === "number" ? value : typeof value}`);
    if (spec.type === "texture" || spec.type === "mesh") return mediaMatches(spec, value, path, extra === "refuse");
    if (Object.hasOwn(spec, "literal")) {
      if (value !== spec.literal) fail(path, "expected literal " + JSON.stringify(spec.literal));
      return value;
    }
    if (spec.union) return choice(spec, value, path, extra, place).made;
    if (spec.fields) return passed(spec, checkedRecord(spec, spec.fields, value, path, extra));
    const given = inColumns(spec, value, path);
    if (!lists.isTable(given)) return checkedList(spec, given, path, extra, place);
    const list = lists.tableOf(given), checked = checkedList(spec, list, path, extra, place) as List;
    if (spec.type === "points") return checked === list ? given : lists.table(checked);
    return checked;
  }

  function checkedField(spec: Kind, item: unknown, path: string, extra: Extra, place: Place = "field") {
    const value = checkedValue(spec, item, path, extra, place);
    return tabled(spec) && !lists.isTable(value) ? hand(spec, value) : value;
  }

  const isColor = (kind: Kind) => kind.type === "color" || kind.type === "vector" && kind.name === "color";
  const colorHint = "a color needs four numbers, red, green, blue, and alpha. Use 1 for opaque.";
  function allowsNull(kind: Kind & { readonly nullable?: boolean }): boolean {
    return kind.type === "any" || kind.literal === null || !!kind.nullable || native(kind).type === "recursive" && allowsNull(unfold(kind)) || !!kind.union?.some(allowsNull);
  }
  function allowsUndefined(kind: Kind, unknown = true): boolean {
    return unknown && kind.type === "any" || kind.type === "undefined" || native(kind).type === "recursive" && allowsUndefined(unfold(kind), unknown) || !!kind.union?.some(part => allowsUndefined(part, unknown));
  }
  function checkedList(spec: Kind, given: unknown, path: string, extra: Extra, place: Place) {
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
    const gaps = spec.type === "points" || spec.type === "array" && allowsNull(items);
    if (lists.isPacked(value)) {
      if (value.absent && !allowsUndefined(items)) fail(path, "unexpected undefined item");
      if (!gaps && value.holed && (!value.absent || value.open().includes(null))) fail(path, "unexpected null item");
      const strict = value.rows || valued(items), made = strict && relaid(spec, value);
      if (made) return passed(spec, made);
      if (!value.rows && !(value.far && counted(items))) {
        const samples = value.kinds(), checked = samples.map(([i, item]) => checkedValue(items, item, `${path}[${i}]`, extra, place));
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
      if (item === null && place === "layers") { same = false; continue; }
      const checked = item === 0 && items.type === "number" ? 0 : matches(items, item) || gaps && item === null ? item
        : checkedField(items, item, `${path}[${i}]`, extra, "field");
      same &&= Object.is(checked, item);
      copy.push(checked);
    }
    return passed(spec, same ? list : lists.named(lists.seal(copy), lists.extraOf(value)));
  }

  function copyBytes(value: NodeJS.TypedArray) {
    if (value.buffer instanceof SharedArrayBuffer) {
      const Type = value.constructor as new (buffer: ArrayBufferLike) => NodeJS.TypedArray;
      return new Type(value.buffer.slice(value.byteOffset, value.byteOffset + value.byteLength));
    }
    return value instanceof Uint8Array ? new Uint8Array(value) : value.slice();
  }
  const bytes = (value: NodeJS.TypedArray) => own(copyBytes(value));
  function readOnce(value: unknown, seen?: Map<object, object>): unknown {
    if (!value || typeof value !== "object" || owned.has(value) || bulk(value)) return value;
    const prior = seen?.get(value);
    if (prior) return prior;
    if (lists.isTyped(value) || date(value) || isCollection(value)) {
      const made = snapshot(value, "answer", true);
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

  const frames = new WeakMap<object, { copy: Results; pixels: ArrayBufferView }>();
  function fieldsOf(value: object, seen?: Map<object, object>) {
    const copy = (Array.isArray(value) ? value.slice() : dictionary(value)) as Record<string, unknown>;
    seen?.set(value, copy);
    if (Array.isArray(copy) && copy.length >= LONG && copy.every(isScalar)) return copy;
    for (const key in copy) {
      const item = copy[key];
      if (item && typeof item === "object" && !owned.has(item)) {
        if (!seen) seen = new Map([[value, copy]]);
        if (key === "data" && (item instanceof Uint8Array || item instanceof Float16Array) && item.byteLength >= (8 << 20) &&
          typeof copy.width === "number" && typeof copy.height === "number" &&
          item.length === 4 * copy.width * copy.height && !seen.has(item)) {
          const plain = Object.keys(copy).length === 3, last = plain && frames.get(item);
          if (last && last.copy.width === copy.width && last.copy.height === copy.height && Buffer.compare(lists.bytes(last.pixels), lists.bytes(item)) === 0) {
            seen.set(item, last.pixels);
            seen.set(value, last.copy);
            return last.copy;
          }
          const pixels = item instanceof Uint8Array ? new Uint8Array(new SharedArrayBuffer(item.length)) : copyBytes(item);
          if (pixels instanceof Uint8Array) pixels.set(item);
          seen.set(item, own(pixels));
          if (plain) frames.set(item, { copy, pixels });
        }
        copy[key] = readOnce(item, seen);
      }
    }
    return copy;
  }

  function alternatives(members: readonly Kind[], value: unknown) {
    if ((Array.isArray(value) || lists.isPacked(value)) && (value.length === 3 || value.length === 4) && members.some(isColor)) {
      const plain = members.filter(member => !isColor(member));
      if (plain.length) return [plain, members.filter(isColor)];
    }
    if (lists.isTable(value) || Array.isArray(value) && lists.supplied(value) || lists.isPacked(value) && !value.layout.bare) {
      const columns = members.filter(member => member.type === "points");
      if (columns.length && columns.length < members.length) return [columns, members.filter(member => member.type !== "points")];
    }
    return [members];
  }

  function choice({ union = [] }: Pick<Kind, "union">, value: unknown, path: string, extra: Extra = "keep", place: Place = "port"): { readonly member: Kind; readonly made: unknown } {
    const sure = union.find(member => matches(member, value) || Object.hasOwn(member, "literal") && member.literal === value);
    if (sure) return { member: sure, made: value };
    const given = value !== null && typeof value === "object" && !bulk(value) ? value : null;
    const near = given ? union.filter(member => alike(member, given)) : [];
    if (near.length === 1) return { member: near[0], made: checkedValue(near[0], value, path, extra, place) };
    const failures = new Map<Kind, string>();
    for (const group of alternatives(near.length ? near : union, value)) for (const way of new Set<Extra>(["refuse", extra])) for (const member of group) try {
      return { member, made: checkedValue(member, value, path, way, place) };
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      failures.set(member, error.message.replace(path + ": ", ""));
    }
    if (union.every(member => Object.hasOwn(member, "literal"))) {
      const words = union.map(member => JSON.stringify(member.literal)), last = words.pop();
      fail(path, `expected ${words.length ? words.join(", ") + " or " : ""}${last}, got ${value === null ? "null" : typeof value === "object" ? "object" : JSON.stringify(value)}`);
    }
    return fail(path, "no union member matched (" + [...failures.values()].join(" | ") + ")");
  }

  function having(test: (kind: Kind) => boolean) {
    const known = new WeakMap<Shape, boolean>();
    return function holds(spec: Branch): boolean {
      if (test(spec)) return true;
      let found = known.get(spec);
      if (found === undefined)
        known.set(spec, found = (spec.union ?? spec.parts ?? (spec.fields ? [...Object.values(spec.fields), spec.index] : [spec.optional ?? spec.items ?? spec.body])).some(part => part && holds(part)));
      return found;
    };
  }
  const valued = having(kind => kind.literal != null || ["template", "tuple", "recursive"].includes(kind.type)), counted = having(kind => typeof kind.literal === "number"), colored = having(isColor);

  function cableLimits(wanted: Kind, given?: Kind): Kind {
    if (!given || !colored(wanted) || !colored(given)) return wanted;
    if (wanted.union) {
      if (isColor(given)) return wanted.union.find(isColor) ?? wanted;
      return { ...wanted, union: wanted.union.map(member => cableLimits(member, given)) };
    }
    if (wanted.items && given.items) return { ...wanted, items: cableLimits(wanted.items, given.items) };
    if (wanted.optional) return { ...wanted, optional: cableLimits(wanted.optional, given.optional ?? given) };
    if (wanted.fields && given.fields) {
      const fields = Object.entries(wanted.fields).map(([key, kind]) => [key, cableLimits(kind, given.fields![key])]);
      return { ...wanted, fields: Object.fromEntries(fields) };
    }
    return wanted;
  }

  const { rowsOf, rowsLike } = make.rows({ weaver, dictionary, whole: bulk, list: (x): x is readonly unknown[] => Array.isArray(x) && !lists.extraOf(x), isRecord: lists.isRecord, sameValue });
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
    for (const group of alternatives(spec.union ?? [spec], value)) for (const member of group) try {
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
    if (lists.isTable(value)) {
      if (spec.type === "points") return value;
      if (spec.type === "array" || spec.type === "any" || spec.union?.some(kind => kind.type === "array")) value = lists.tableOf(value);
    }
    if (value === null || typeof value !== "object" || !tabled(spec)) return lists.open(value);
    const cache = tables(spec);
    let made = cache.get(value);
    if (made === undefined) cache.set(value, made = tableFor(spec, value));
    if (!made && spec.type === "points") throw new Refused("Every item needs the same kind of values");
    return made ?? lists.open(value);
  }

  const longPorts = (specs: Table<Kind>) => Object.keys(specs).filter(name => mayBeLong(specs[name]));

  const memberOf = (key: string) => (name: string) => name.startsWith(key) && /^(0|[1-9][0-9]*)$/.test(name.slice(key.length)) && Number(name.slice(key.length)) <= 0xffffffff;

  function bundler(names: Table<readonly string[]>, wants: Table<Kind>) {
    const groups = Object.entries(names), owned = new Set(groups.flatMap(([, members]) => members));
    if (!groups.length) return (values: Results) => values;
    return (values: Results) => {
      const whole = dictionary();
      if (owned.size < Object.keys(values).length) for (const name in values) if (!owned.has(name)) whole[name] = values[name];
      for (const [key, members] of groups) {
        whole[key] = Object.freeze(members.map(name => hand(wants[name], values[name])));
      }
      return whole;
    };
  }

  function passed(spec: Kind, value: object) {
    known.set(value, spec);
    return value;
  }

  function checkedOutputs(outputs: Table<Kind>, answer: Results): Results {
    const value = dictionary();
    for (const name in outputs) value[name] = fitting(outputs[name], answer[name], name);
    return value;
  }

  function fitting(spec: Kind, given: unknown, name: string, extra: Extra = "keep"): unknown {
    if (given === undefined) return;
    if (matches(spec, given)) return given === 0 ? 0 : given;
    const kind = spec.optional ?? spec, path = "outputs." + name;
    const value = lists.stored(given) ?? given;
    if (known.get(value as object) === kind) return value;
    if (kind.type === "array" && (value instanceof Float64Array || Array.isArray(value)) && (kind.length === undefined || kind.length === value.length)) {
      const items = kind.items;
      if (Array.isArray(value) && items?.type === "vector" && items.items?.type === "number" && items.length) {
        const packed = lists.pack(value);
        if (packed && lists.isPacked(packed) && packed.layout.bare && !packed.holed && !packed.layout.cols && packed.layout.widths[0] === items.length)
          return passed(kind, packed);
      } else {
        const packed = lists.scalarColumn(value, items?.type);
        if (packed) return passed(kind, packed);
      }
    }
    const sent = inColumns(kind, value, path);
    const checked = checkedValue(kind, lists.isTable(sent) ? lists.tableOf(sent) : sent, path, extra);
    if (!Array.isArray(checked) && !lists.isPacked(checked)) return checked;
    const fit = Array.isArray(checked) && checked.length >= LONG && lists.pack(checked, list => rowsIn(spec, list)) || checked;
    if (lists.isTable(sent) && (extra !== "input" || fit === lists.tableOf(sent))) lists.tell(fit, sent);
    return passed(kind, fit);
  }

  function received(spec: Kind, value: unknown, name: string) {
    return colored(spec) ? fitting(spec, value, name, "input") : value;
  }

  function shapeIn(value: unknown, exact = false): Kind {
    if (value === null || typeof value !== "object" || isSound(value) || lists.isTable(value) || lists.isTyped(value) || date(value) || isCollection(value)) return exact || value == null || typeof value === "object" ? valueShape(value) : loosely(value as Literal);
    if (buffers.has(value)) return "mesh" in about.get(value) ? meshOf({}) : texture();
    if (!Array.isArray(value) && !lists.isPacked(value)) return struct(mapRecord(value as Table<unknown>, "value", any));
    const kinds = Array.from({ length: Math.min(value.length, 100) }, (_, i) => shapeIn(lists.at(value, i))), [items = any()] = kinds;
    return array(kinds.every(kind => sameValue(kind, items)) ? items : any(), value.length);
  }

  function inWords(kind: Kind) {
    if (!kind.name && kind.type === "vector" && kind.length) return kind.length + (kind.length === 1 ? " number" : " numbers");
    if (!kind.name && kind.type === "struct" && kind.fields) {
      const names = Object.keys(kind.fields);
      if (names.length === 1) return names[0];
    }
    return "\ue000" + JSON.stringify({ one: kind }) + "\ue001";
  }
  function misfit(label: string, spec: Kind, value: unknown): string {
    const wrong = (type: Kind, item: unknown) => {
      try { checkedValue(type, item, label); return false; } catch { return true; }
    };
    const parts = spec.fields ?? spec.mesh, within = (spec.fields ? value : (about.get(value as object) as { readonly mesh?: object } | undefined)?.mesh) as Table<unknown> | null | undefined;
    if (parts && within && typeof within === "object" && !Array.isArray(within)) {
      const missing = Object.keys(parts).find(key => !parts[key].optional && !Object.hasOwn(within, key));
      if (missing) return `${label} needs “${missing}”, but it is missing` + (hint(spec) || ".");
      const bad = spec.fields && Object.keys(parts).find(key => Object.hasOwn(within, key) && wrong(parts[key].optional ?? parts[key], within[key]));
      if (bad) return misfit(`“${bad}” in ${label}`, parts[bad].optional ?? parts[bad], within[bad]);
    }
    if (Array.isArray(value) && kindsOf(spec).some(kind => kind.type === "vector" && kind.length === value.length || isColor(kind) && value.length === 3)) {
      if (value.length === 3 && kindsOf(spec).some(isColor)) return label + ": " + colorHint;
      if (value.includes(null) || value.includes(undefined)) return `${label} needs ${inWords(spec)}.`;
    }
    if (spec.items && Array.isArray(value) && (spec.length === undefined || spec.length === value.length)) {
      const { items } = spec, i = value.findIndex(item => wrong(items, item));
      if (i >= 0) return misfit(`item ${i} of ${label}`, items, value[i]);
    }
    const exact = [spec, ...spec.union ?? []].some(type => type.type === "literal");
    return `${label} needs ${inWords(spec)}, but ${inWords(shapeIn(value, exact))} arrived.`;
  }

  const ways: readonly Way[] = ["flat", "number", "text"];
  function bears(spec: Kind, value: unknown): boolean {
    const kind = native(spec);
    if (kind.type === "template") return typeof value === "string" && template(kind, value);
    if (kind.type === "recursive") return bears(unfold(spec), value);
    return spec.type === "any" || matches(spec, value) || spec.literal === value || !!spec.union?.some(part => bears(part, value));
  }
  function borne(spec: Kind, value: unknown) {
    for (const way of ways) {
      const made = lists.turn(way, value);
      if (bears(spec, made)) return made;
    }
  }
  function* forms(value: unknown) {
    yield value;
    for (const way of ways) {
      const made = lists.turn(way, value);
      if (made !== value) yield made;
    }
  }
  function fitted(spec: Kind, value: unknown, name: string) {
    const alone = typeof value !== "object", made = alone ? borne(spec, value) : undefined;
    if (made !== undefined) return made;
    if (single.includes(spec.type)) return checkedValue(spec, value, name);
    let refused;
    for (const form of forms(value)) try {
      return checkedValue(spec, form, name, colored(spec) ? "input" : "keep");
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      refused ??= error;
    }
    throw refused;
  }
  function convert(turn: Conversion, value: unknown): unknown {
    if (value == null) return value;
    if (typeof turn === "string") return lists.turn(turn, value);
    if ("each" in turn) return lists.mapped(value as List, item => convert(turn.each, item));
    const { member } = choice(turn.choose, value, "input");
    const way = turn.choose.ways[turn.choose.union.indexOf(member)];
    return way ? convert(way, value) : value;
  }
  function arriving({ turns, unsure, wants }: Step, name: string, value: unknown) {
    const turn = turns[name];
    if (turn) return convert(turn, value);
    return unsure.has(name) && value != null && typeof value !== "object" ? borne(wants[name], value) ?? value : value;
  }

  const scalar = memo((kind: Kind) => kindsOf(kind).every(({ type }) =>
    type === "number" || type === "string" || type === "boolean" || type === "literal"));

  function admit(step: Step, name: string, value: unknown, quiet = false) {
    if (value === undefined || !step.unsure.has(name)) return value;
    const spec = step.wants[name], kind = step.slots[name].port ?? step.slots[name].kind;
    if (value === null) {
      if (allowsNull(spec)) return null;
      if (quiet) return;
      throw sentenceOf(step.labels[name], spec, value);
    }
    if (quiet && scalar(spec)) {
      const made = typeof value === "object" ? undefined : borne(spec, value);
      return made === undefined ? undefined : limited(kind, made);
    }
    const seen = typeof value === "object" ? step.seen[name] ??= new WeakMap() : null;
    let result = seen?.get(value as object);
    if (!result) {
      try {
        result = { value: limited(kind, fitted(spec, value, name)) };
      } catch (error) {
        if (!(error instanceof TypeError)) throw error;
        if (quiet) return;
        result = { error: sentenceOf(step.labels[name], spec, value) };
      }
      seen?.set(value as object, result);
    }
    if (result.error) {
      if (quiet) return;
      throw result.error;
    }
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
    const form = native(kind);
    if (form.type === "recursive") return once(value => holdOf(unfold(kind))?.(value) ?? value);
    if (form.type === "tuple" && form.parts.some(holdOf)) return once(value => {
      const list = lists.open(value);
      if (!Array.isArray(list)) return value;
      const next = list.map((part, i) => limited(tuplePart(form, i, list.length), part));
      return sameValues(next, list) ? value : lists.seal(next);
    });
    if ((form.type === "set" || form.type === "map") && form.parts.some(holdOf)) return once(value => {
      if (!isCollection(value)) return value;
      const made = collection(value, (item, _, key) => limited(form.parts[key ? 0 : form.parts.length - 1], item));
      return sameValue(value, made) ? value : own(made);
    });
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
    const index = (kind as Kind & { index?: Kind }).index;
    const other = index && holdOf(index);
    return !parts.length && !other ? null : once(value => {
      if (typeof value !== "object" || Array.isArray(value) || bulk(value)) return value;
      const old = value as Table<unknown>;
      let now: Record<string, unknown> | undefined;
      const apply = (name: string, hold: Hold) => {
        const next = hold(old[name]);
        if (!Object.is(next, old[name])) (now ??= dictionary(old))[name] = next;
      };
      for (const [name, hold] of parts) if (Object.hasOwn(old, name)) apply(name, hold);
      if (other) for (const name of Object.keys(old)) if (!Object.hasOwn(fields, name)) apply(name, other);
      return now ? own(now) : value;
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
    const list = Array.isArray(value) ? value : lists.open(value) as readonly unknown[], now = list.map(item => hold(item));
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
      if (this.#mark(name, earlier)) this.heard?.(name);
    }
    take(names: Iterable<string>) {
      this.begin();
      for (const name of names) this.#mark(name);
      this.end(true);
    }
    all() {
      for (const name of this.names) this.note(name);
    }
    idle(name: string) { return this.marks[name] < this.#last; }
    fits(was: Config, now: Config) { return Object.keys({ ...was, ...now }).every(name => this.idle(name) || sameValue(was[name], now[name])); }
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
    atKey, holdOf, limited, supplied, colored, allowsUndefined, cableLimits, Reading, portsOf, sameValues, buffers, about, extent, fail, trace, reason, strictly, emptyOutputs, portioned, fullOutputs, plain, record, exactKeys, mapRecord, Print,
    answerOf, readOnce, settled, snapshot, sentenceOf, sentence, valueShape, common, named, inWords, checkedValue, tabled, flat, widthOf, roomOf, hand, longPorts, memberOf, bundler,
    checkedOutputs, received, fitted, admit, convert, arriving, kept, sameValue, bulk, wireValue, summary, mediaIn,
  };
};
