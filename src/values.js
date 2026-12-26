export default (api) => {
  "use strict";
  const { core: { inWords, literal, plural, struct, tuple }, lists, explain, Retold, Refused, make, isSound, locate, weaver } = api;
  const { LONG } = lists;

  function fail(path, message) {
    throw new Refused(`${path}: ${message}`);
  }

  const trace = error => explain(error, locate);
  const reason = error => error?.split("\n    at ", 1)[0] ?? null;
  const strictly = ({ id }, error) => new Retold(id + ": " + trace(error));

  function isScalar(value) {
    return value === null || typeof value === "string" || typeof value === "boolean" || Number.isFinite(value);
  }

  function put(object, key, value) {
    if (key !== "__proto__") object[key] = value;
    else Object.defineProperty(object, key, { value, writable: true, enumerable: true, configurable: true });
  }

  function emptyOutputs(outputs) {
    const values = {};
    for (const key of Object.keys(outputs)) put(values, key, null);
    return Object.freeze(values);
  }

  function portioned(outputs, value) {
    const names = Object.keys(outputs);
    return sameValue(names, Object.keys(value)) ? value : Object.freeze(Object.fromEntries(names.map(name => [name, value[name] ?? null])));
  }

  function plain(value, path) {
    const prototype = value !== null && typeof value === "object" ? Object.getPrototypeOf(value) : undefined;
    if (prototype !== Object.prototype && prototype !== null) {
      fail(path, "expected a plain object" + (value === undefined ? ". Did you forget to return it?" : ""));
    }
  }

  function record(value, path) {
    plain(value, path);
    for (const key of Reflect.ownKeys(value)) {
      const prop = Object.getOwnPropertyDescriptor(value, key);
      if (typeof key !== "string" || !key.trim() || !prop.enumerable || !("value" in prop)) {
        fail(path, `expected a named data property, got ${String(key)}`);
      }
    }
    return value;
  }

  function exactKeys(obj, required, path) {
    for (const key of required) {
      if (!Object.hasOwn(obj, key)) fail(path, `missing ${key}`);
    }
    const allowed = new Set(required);
    for (const key of Object.keys(obj)) {
      if (!allowed.has(key)) fail(path, `unexpected ${key}`);
    }
  }

  function mapRecord(obj, path, transform) {
    return Object.fromEntries(
      Object.entries(record(obj, path)).map(([name, value]) => [
        name,
        transform(value, `${path}.${name}`),
      ]),
    );
  }

  function extent(n, path, min = 0, max = 0xffffffff) {
    if (!Number.isInteger(n) || n < min || n > max) fail(path, "invalid dimension " + n);
    return n;
  }

  class Print {
    constructor(bytes, number) {
      Object.assign(this, { bytes, number });
      Object.freeze(this);
    }
    toJSON() { return String(this.number ?? Bun.hash(this.bytes)); }
  }

  const settled = new WeakSet(), MARKED = 16;
  let counted = 0;

  function isSettled(value, depth = 0) {
    if (settled.has(value) || whole(value)) {
      counted += MARKED;
      return true;
    }
    if (!Object.isFrozen(value) || depth > 64) return false;
    const list = Array.isArray(value);
    if (!list && (Object.getPrototypeOf(value)?.constructor ?? Object) !== Object) return false;
    const items = list ? value : Object.values(value);
    counted += items.length;
    for (const item of items)
      if (isScalar(item) ? Object.is(item, -0) : typeof item !== "object" || !isSettled(item, depth + 1)) return false;
    return true;
  }

  function snapshot(value, path, lasts = false, above = null) {
    if (isScalar(value)) return value === 0 ? 0 : value;
    if (value === undefined) fail(path, "has no value");
    if (typeof value === "number") fail(path, "expected a finite number, got " + value);
    if (typeof value === "function") fail(path, "unexpected function. Did you mean " + value.name + "()?");
    if (typeof value !== "object") fail(path, "expected plain data, got " + typeof value);
    if (value instanceof Print || lists.isTable(value)) return value;
    const before = counted, done = lasts && isSettled(value);
    let copy = value;
    if (!done) {
      counted = before;
      for (let up = above; up; up = up.above) if (up.value === value) fail(path, "recursive reference");
      const here = { value, above };
      if (Array.isArray(value)) {
        copy = [];
        for (const item of value)
          copy.push(item === 0 ? 0 : isScalar(item) ? item : snapshot(item, path + "[" + copy.length + "]", lasts, here));
        counted += copy.length;
        if (lists.isHoled(value)) lists.mark(copy);
      } else {
        const kind = Object.getPrototypeOf(value)?.constructor;
        if (kind && kind !== Object) fail(path, "expected plain data, got " + (kind.name || "a class"));
        plain(value, path);
        copy = { ...value };
        const keys = Object.keys(copy);
        if (Reflect.ownKeys(value).length > keys.length) record(value, path);
        for (const key of keys) {
          const item = copy[key];
          if (item === 0 ? Object.is(item, -0) : !isScalar(item)) put(copy, key, item === 0 ? 0 : snapshot(item, path + "." + key, lasts, here));
        }
        counted += keys.length;
      }
      if (lasts) Object.freeze(copy);
    }
    if (lasts && counted - before >= MARKED) settled.add(copy);
    return copy;
  }

  function sameValue(a, b) {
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
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length &&
      keys.every((key) => Object.hasOwn(b, key) && sameValue(a[key], b[key]));
  }

  const sameValues = (a, b) => a.every((value, i) => sameValue(value, b[i]));

  function kept(value, prior) {
    if (!prior || value === prior) return value;
    let copy;
    for (const name in value) {
      const list = lists.adopt(value[name], prior[name]);
      if (list !== value[name]) (copy ??= { ...value })[name] = list;
    }
    return copy ?? value;
  }

  const TOLD = 6;
  function countOf(value) {
    if (lists.isTable(value)) return lists.tableOf(value).length;
    if (!Array.isArray(value) && !lists.isPacked(value)) return null;
    for (let i = 0; i < value.length; i++) if (i === TOLD || !isScalar(lists.at(value, i))) return value.length;
    return value.length ? null : 0;
  }

  function recordOf(kind, value) {
    const { optional, union, fields } = kind ?? {};
    if (optional) return recordOf(optional, value);
    if (union) return union.map(member => recordOf(member, value)).find(Boolean);
    return fields && Object.keys(value).every(name => Object.hasOwn(fields, name)) ? kind : undefined;
  }

  function sizesIn(value, { fields }) {
    return Object.keys(value).flatMap(name => {
      const item = value[name], kind = fields[name].optional ?? fields[name];
      if (item === null || typeof item !== "object" || kind.vector || item.texture || isSound(item)) return [];
      if (buffers.has(item)) return wireValue(item);
      const count = countOf(item), record = count === null && recordOf(kind, item);
      if (record) return sizesIn(item, record);
      const listed = [kind, ...kind.union ?? []].find(member => member.items?.name);
      return count ? plural(count, listed?.items.name ?? sentence(name).toLowerCase().replace(/s$/, "")) : [];
    });
  }

  function wireValue(value, kind, inside = false) {
    if (value === undefined) return "Unavailable";
    if (value === null) return inside ? "—" : "Nothing";
    if (typeof value === "string") {
      const text = inside ? value.slice(0, 200).trim().replace(/\s+/g, " ") : value;
      return `“${text.length > 120 ? text.slice(0, 120).toWellFormed() + "…" : text}”`;
    }
    if (typeof value === "number") return value.toLocaleString("en", { maximumSignificantDigits: 6, useGrouping: false });
    if (typeof value !== "object") return String(value);
    if (isSound(value)) return "Sound";
    if (buffers.has(value)) return value.texture ? value.texture.width + " × " + value.texture.height : plural(value.vertices / 3, "triangle");
    const count = countOf(value);
    if (count !== null) return plural(count, "item");
    if (Array.isArray(value) || lists.isPacked(value)) return Array.from({ length: value.length }, (_, i) => wireValue(lists.at(value, i))).join(", ");
    const record = recordOf(kind, value);
    if (record?.name) return sizesIn(value, record).join(", ");
    const names = Object.keys(value), part = name => {
      const item = value[name], called = name.slice(0, 40);
      const said = inside && item !== null && typeof item === "object" ? "" : wireValue(item, record?.fields[name], true);
      return said ? called + " " + said : called;
    };
    return names.slice(0, TOLD).map(part).join(", ") + (names.length > TOLD ? " …" : "");
  }

  const bulk = value => buffers.has(value) || lists.isPacked(value) || lists.isTable(value);
  const whole = value => bulk(value) || isSound(value);
  const buffers = new WeakMap();

  const sentenceOf = (label, kind, value, way = "") => {
    const words = misfit(label, kind, value);
    return new Refused(words[0].toUpperCase() + words.slice(1) + way);
  };

  function sentence(name) {
    const words = { in: "input", out: "output" }[name] ??
      name.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[_\s-]+/g, " ").trim().toLowerCase();
    return words.charAt(0).toUpperCase() + words.slice(1);
  }

  function mediaMatches(spec, value, path) {
    const key = spec.texture ? "texture" : "mesh";
    if (!buffers.has(value) || !value[key]) fail(path, "expected a " + (key === "mesh" ? key : "picture"));
    for (const [k, expected] of Object.entries(spec[key])) {
      const actual = value[key][k];
      if (key === "mesh") {
        if (!Object.hasOwn(value.mesh, k)) fail(path, "missing mesh attribute " + k);
        const matches =
          expected === "number"
            ? actual === "number"
            : actual !== "number" && expected.length === actual.length;
        if (!matches) fail(path, "incompatible attribute " + k);
      } else if (expected !== "*" && actual !== expected) fail(path, "incompatible " + key + "." + k);
    }
    return value;
  }

  function simple(fields, value) {
    const prototype = Object.getPrototypeOf(value), checked = {};
    if (prototype !== Object.prototype && prototype !== null) return;
    for (const name in value) {
      const item = value[name], spec = fields[name];
      if (item !== null && !matches(spec, item) || spec === undefined) return;
      checked[name] = item === 0 ? 0 : item;
    }
    for (const name in fields) if (!Object.hasOwn(checked, name)) return;
    return checked;
  }

  function checkedRecord(fields, value, path, ports = false, loose = null, wide = false) {
    plain(value, path);
    const last = wide && trimmed.get(value);
    if (last && last.fields === fields) return last.checked;
    const checked = {};
    let same = !ports && Object.isFrozen(value);
    for (const name in fields) {
      const spec = fields[name];
      if (!Object.hasOwn(value, name)) {
        if (spec.optional) continue;
        fail(path, "missing " + name);
      }
      const item = value[name] === 0 ? 0 : value[name];
      const fit = (ports && item === null) || matches(spec, item)
        ? item : loose && quick(loose, name, item) || checkedValue(spec.optional ?? spec, ports ? compact(item, spec) : item, path + "." + name, wide);
      if (ports && lists.isTable(item)) lists.tell(fit, item);
      if (loose && !loose[name] && fit !== null && typeof fit === "object" && !valued(spec)) loose[name] = lists.layoutFor(fit);
      put(checked, name, fit);
      same &&= Object.is(fit, value[name]);
    }
    if (!wide) for (const name in value) if (!Object.hasOwn(fields, name)) fail(path, "unexpected " + name);
    if (ports) return checked;
    const names = Object.keys(checked), given = Object.keys(value);
    if (same && given.length === names.length && names.every((name, i) => name === given[i])) return value;
    if (same) trimmed.set(value, { fields, checked });
    return Object.freeze(checked);
  }

  function valueShape(value) {
    if (isSound(value)) return "sound";
    if (Array.isArray(value)) return tuple(...value.map(valueShape));
    if (value && typeof value === "object") return struct(mapRecord(value, "value", valueShape));
    return literal(value);
  }

  function matches(spec, value) {
    return spec === "sound" ? isSound(value) : typeof value === spec && (spec !== "number" || Number.isFinite(value));
  }

  function alike(spec, value) {
    if (typeof spec === "string") return spec === "any";
    if (spec.union) return spec.union.some(member => alike(member, value));
    const length = spec.tuple?.length ?? spec.length;
    return Array.isArray(value) ? !!(spec.items || spec.tuple) && (typeof length !== "number" || length === value.length) : !!spec.fields;
  }

  const types = new Map(), known = new WeakMap(), trimmed = new WeakMap(), lasting = Symbol("lasting");
  const scalars = new WeakMap();
  function common(spec) {
    if (typeof spec === "string") return spec;
    const key = JSON.stringify(spec);
    let type = types.get(key);
    if (!type) {
      type = { ...spec };
      if (spec.fields) type.fields = mapRecord(spec.fields, "fields", common);
      for (const part of ["items", "optional"]) if (spec[part]) type[part] = common(spec[part]);
      for (const part of ["tuple", "union"]) if (spec[part]) type[part] = spec[part].map(common);
      const inner = spec.fields ? Object.values(spec.fields) : spec.tuple ?? [spec.items];
      type[lasting] = inner.some(item => typeof item === "object");
      if (types.size >= 1000) types.clear();
      types.set(key, Object.freeze(type));
    }
    return type;
  }

  function checkedValue(spec, value, path, wide = false) {
    if (value === 0) value = 0;
    if (matches(spec, value) || spec[lasting] && known.get(value) === spec) return value;
    if (spec === "any") {
      if (whole(value) || lists.isHoled(value) || lists.isNested(value)) return value;
      return snapshot(value, path, true);
    }
    if (typeof spec === "string")
      fail(path, `expected ${spec}, got ${value === null ? "nothing" : typeof value === "number" ? value : typeof value}`);
    if (spec.texture || spec.mesh) return mediaMatches(spec, value, path);
    if (Object.hasOwn(spec, "literal")) {
      if (value !== spec.literal) fail(path, "expected literal " + JSON.stringify(spec.literal));
      return value;
    }
    if (spec.union) {
      const last = known.get(value), less = wide && trimmed.get(value);
      if (spec.union.some(member => member === last || matches(member, value) || Object.hasOwn(member, "literal") && member.literal === value)) return value;
      if (less && spec.union.some(member => member.fields === less.fields)) return less.checked;
      const near = value && typeof value === "object" && !whole(value) ? spec.union.filter(member => alike(member, value)) : [];
      if (near.length === 1) return checkedValue(near[0], value, path, wide);
      const failures = [];
      for (const member of spec.union) {
        try {
          return checkedValue(member, value, path, wide);
        } catch (error) {
          if (!(error instanceof TypeError)) throw error;
          failures.push(error.message.replace(path + ": ", ""));
        }
      }
      if (spec.union.every(member => Object.hasOwn(member, "literal"))) {
        const words = spec.union.map(member => JSON.stringify(member.literal)), last = words.pop();
        fail(path, `expected ${words.length ? words.join(", ") + " or " : ""}${last}, got ${value === null ? "nothing" : typeof value === "object" ? "object" : JSON.stringify(value)}`);
      }
      fail(path, "no union member matched (" + failures.join(" | ") + ")");
    }
    if (spec.fields) return passed(spec, checkedRecord(spec.fields, value, path, false, null, wide || Object.isFrozen(value)));
    const few = scalarsOf(spec, value);
    if (few) return few;
    if (lists.isTable(value)) return checkedValue(spec, lists.tableOf(value), path, wide) && value;
    if (!Array.isArray(value) && !lists.isPacked(value)) fail(path, "expected an array");
    const length = value.length;
    const expected = spec.tuple ? spec.tuple.length : spec.length;
    if (typeof expected === "number" && length !== expected)
      fail(path, `expected length ${expected}, got ${length}`);
    if (lists.isPacked(value)) {
      const strict = value.rows || spec.tuple || valued(spec.items), made = strict && fitting(spec, value, wide);
      if (made) return passed(spec, made);
      if (!value.rows && !spec.tuple && !(strict && value.far)) {
        const [checked] = value.kinds().map(([i, item]) => checkedValue(spec.items, item, `${path}[${i}]`, wide));
        if (!strict) return value.layout.bare ? value : value.only(Object.keys(checked));
      }
      value = lists.open(value);
    }
    const long = length >= LONG && typeof spec.items === "string" && spec.items !== "any";
    if (long && scalars.get(value) === spec.items) return value;
    const copy = [];
    let marked = lists.isHoled(value), same = true;
    const holed = marked;
    for (let i = 0; i < length; i++) {
      const type = spec.tuple ? spec.tuple[i] : spec.items, item = value[i];
      if (item === undefined && !Object.hasOwn(value, i)) fail(`${path}[${i}]`, "missing array item");
      const sure = type.fields && known.get(item) === type ? item : scalarsOf(type, item);
      if (sure) {
        same &&= sure === item;
        copy.push(sure);
        continue;
      }
      const checked = item === 0 && type === "number" ? 0 : matches(type, item) || holed && item === null ? item
        : checkedValue(type, item, `${path}[${i}]`, wide);
      if (checked === null || lists.isHoled(checked) || lists.isPacked(checked) || lists.isNested(checked)) marked = true;
      same &&= Object.is(checked, item);
      copy.push(checked);
    }
    const checked = marked ? lists.seal(copy) : same && Object.isFrozen(value) ? value : Object.freeze(copy);
    if (long) scalars.set(checked, spec.items);
    return passed(spec, checked);
  }

  function scalarsOf({ items, length }, value) {
    if (typeof items !== "string" || !Array.isArray(value)) return null;
    const count = value.length;
    if (count >= LONG || typeof length === "number" && length !== count) return null;
    for (let i = 0; i < count; i++) {
      const item = value[i];
      if (typeof item !== items || items === "number" && (item * 0 !== 0 || Object.is(item, -0))) return null;
    }
    return Object.isFrozen(value) ? value : Object.freeze([...value]);
  }

  const numeric = new WeakMap();
  function valued(spec) {
    if (typeof spec === "string") return false;
    if (Object.hasOwn(spec, "literal")) return spec.literal !== null;
    if (!numeric.has(spec))
      numeric.set(spec, (spec.union ?? spec.tuple ?? (spec.fields ? Object.values(spec.fields) : [spec.optional ?? spec.items])).some(part => part && valued(part)));
    return numeric.get(spec);
  }

  const { rowsOf, rowsLike } = make.rows({ weaver, whole: value => whole(value), isMarked: lists.isMarked });
  function* rowsIn(spec, list) {
    if (spec === "any") yield* [rowsLike(list), rowsOf(spec)];
    for (const part of spec.union ?? (spec.optional ? [spec.optional] : [])) yield* rowsIn(part, list);
    if (spec.items && !spec.points) yield* spec.items === "any" ? rowsIn("any", list) : [rowsOf(spec.items)];
  }

  function fitting({ items, points }, value, wide) {
    if (value.rows && items === "any") return value;
    const layout = !items || points ? null : rowsOf(items);
    return layout && (layout === value.layout ? value : lists.again(value, layout, wide));
  }

  const empties = spec => spec === "any" || spec.literal === null || !!spec.union?.some(empties);
  const mayMiss = spec => spec.union ? spec.union.some(mayMiss) : !!spec.items && empties(spec.items);
  const compact = (value, spec) => ArrayBuffer.isView(value) ? lists.numbers(value) ?? (value.length === undefined ? value : Array.from(value)) : Array.isArray(value) ? value.length >= LONG && lists.pack(value, mayMiss(spec) || undefined, list => rowsIn(spec, list)) || value : lists.tableOf(value) ?? value;

  const quick = (loose, name, item) => item !== null && typeof item === "object" && loose[name]?.copy(item);

  function mayBeLong(spec) {
    if (typeof spec === "string") return spec === "any";
    if (spec.union) return spec.union.some(mayBeLong);
    if (spec.optional) return mayBeLong(spec.optional);
    return !!spec.items && (!(spec.length < LONG) || mayBeLong(spec.items));
  }

  const tabled = spec => !!(spec?.points || spec?.union?.some(tabled));
  const holdsKind = (spec, kind) => spec.union ? spec.union.some(part => holdsKind(part, kind)) : spec.optional ? holdsKind(spec.optional, kind)
    : spec === kind || !!spec.items && !!kind.items && (spec.length === "*" || spec.length === kind.length);
  const handed = new WeakMap();

  function tableFor(spec, value) {
    for (const member of spec.union ?? [spec]) try {
      if (!member.points) return checkedValue(member, value, "", true) && null;
      const { fields } = member.items, names = Object.keys(fields);
      if (!lists.isPacked(value) && !Array.isArray(value)) continue;
      if (lists.isPacked(value) && !value.rows ? value.layout.bare : (value.rows ?? value).some(item => item !== null && (typeof item !== "object" || Array.isArray(item)))) continue;
      const { points, columns } = lists.table(value, Object.fromEntries(names.map(name => [name, widthOf(fields[name])])));
      if (names.every(name => points[name] ? holdsKind(fields[name], points[name]) || points[name] === "any" && holdsEach(fields[name], columns[name]) : fields[name].optional))
        return lists.table(value);
    } catch { continue; }
    return null;
  }

  const holdsEach = (spec, column) => lists.dataOf(column).every(x => x === undefined || checkedValue(spec, x, "", true) !== undefined);

  const flat = ["number", "string", "boolean"];
  const widthOf = spec => spec.union || spec.optional ? widthOf(spec.optional ?? spec.union[0]) : spec.items ? spec.length === "*" ? 1 : spec.length
    : -flat.indexOf(spec);
  const roomOf = spec => Math.max(1, widthOf(spec));

  function hand(spec, value) {
    if (value === null || typeof value !== "object" || !tabled(spec)) return lists.lend(value);
    let known = handed.get(value);
    if (known?.spec !== spec) handed.set(value, known = { spec, made: tableFor(spec, value) });
    if (!known.made && spec.points) throw new Refused("Every item needs the same kind of values");
    return known.made ?? lists.lend(value);
  }

  const longPorts = specs => Object.keys(specs).filter(name => mayBeLong(specs[name]));

  const memberOf = key => name => name.startsWith(key) && /^(0|[1-9][0-9]*)$/.test(name.slice(key.length)) && Number(name.slice(key.length)) <= 0xffffffff;

  function bundler(names) {
    const groups = Object.keys(names), members = Object.values(names), owned = new Set(members.flat());
    if (!groups.length) return values => values;
    return values => {
      const whole = {};
      if (owned.size < Object.keys(values).length) for (const name in values) if (!owned.has(name)) whole[name] = values[name];
      for (let i = 0; i < groups.length; i++) {
        const from = members[i], list = whole[groups[i]] = [];
        for (let k = 0; k < from.length; k++) list.push(values[from[k]]);
      }
      return Object.freeze(whole);
    };
  }

  function passed(spec, value) {
    if (spec[lasting]) known.set(value, spec);
    return value;
  }

  function checkedOutputs(def, outputs, value, loose) {
    if (value === null) return emptyOutputs(outputs);
    if (value === undefined)
      fail("outputs", "execute returned undefined. Did you forget to return a value?");
    if (typeof value.then === "function")
      fail("outputs", "expected a plain object, not a promise. Declare async execute() to run it in the background");
    if (typeof value !== "object" || Array.isArray(value)) {
      const names = Object.keys(outputs);
      const example = names.map(name => JSON.stringify(name) + ": value").join(", ");
      fail("outputs", "execute must return named outputs. Try return {" + example + "}");
    }
    try {
      return loose && simple(outputs, value) || checkedRecord(outputs, value, "outputs", true, loose);
    } catch (error) {
      for (const name in outputs) {
        const [first, ...outer] = holeIn(outputs[name], value[name])?.reverse() ?? [];
        if (first !== undefined) throw new Refused(`Item ${first} of ${outer.map(i => `item ${i} of `).join("")}“${sentence(name)}” is empty. If that is meant, give back withGaps(list).`);
      }
      throw error;
    }
  }

  function holeIn(spec, value) {
    if (spec.union) return spec.union.map(part => holeIn(part, value)).find(Boolean);
    if (!spec.items || !Array.isArray(value) || lists.isHoled(value)) return;
    const at = empties(spec.items) ? -1 : value.indexOf(null);
    if (at >= 0) return [at];
    for (const [i, item] of value.entries()) {
      const inner = holeIn(spec.items, item);
      if (inner) return [i, ...inner];
    }
  }

  function shapeIn(value, exact) {
    if (value === null) return literal(null);
    if (isSound(value)) return "sound";
    if (typeof value !== "object") return exact || typeof value === "boolean" ? literal(value) : typeof value;
    if (value.mesh && buffers.has(value)) return { mesh: {} };
    if (value.texture && buffers.has(value)) return { texture: { width: value.texture.width, height: value.texture.height } };
    if (!Array.isArray(value) && !lists.isPacked(value)) return { fields: mapRecord(value, "value", () => "any") };
    const kinds = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i))
      .filter(item => item !== null).map(item => typeof item === "boolean" ? "boolean" : shapeIn(item));
    const [items = "any"] = kinds;
    return { length: value.length, items: kinds.every(kind => sameValue(kind, items)) ? items : "any" };
  }

  function misfit(label, spec, value) {
    const wrong = (type, item) => {
      try { return checkedValue(type, item, label, true) === undefined; } catch { return true; }
    };
    const parts = spec.fields ?? spec.mesh, within = spec.fields ? value : value?.mesh;
    if (parts && within && typeof within === "object" && !Array.isArray(within)) {
      const missing = Object.keys(parts).find(key => !parts[key].optional && !Object.hasOwn(within, key));
      if (missing) return `${label} needs “${missing}”, but it is missing.`;
      const bad = spec.fields && Object.keys(parts).find(key => Object.hasOwn(value, key) && wrong(parts[key].optional ?? parts[key], value[key]));
      if (bad) return misfit(`“${bad}” in ${label}`, parts[bad].optional ?? parts[bad], value[bad]);
    }
    if (spec.items && Array.isArray(value) && (spec.length === "*" || spec.length === value.length)) {
      const i = value.findIndex(item => item !== null && wrong(spec.items, item));
      if (i >= 0) return misfit(`item ${i} of ${label}`, spec.items, value[i]);
    }
    const exact = [spec, ...spec.union ?? []].some(type => type.literal != null);
    return `${label} needs ${inWords(spec)}, but ${inWords(shapeIn(value, exact))} arrived.`;
  }

  const ways = ["flat", "number", "text"];
  const bears = (spec, value) => spec === "any" || matches(spec, value) || spec.literal === value || !!spec.union?.some(part => bears(part, value));
  function borne(spec, value) {
    for (const way of ways) {
      const made = lists.turn(way, value);
      if (bears(spec, made)) return made;
    }
  }
  function* forms(value) {
    yield* [value, lists.sole(value)];
    for (const way of ways) {
      const made = lists.turn(way, value);
      if (made !== value) yield* [made, lists.sole(made)];
    }
  }
  function fitted(spec, value, name) {
    const alone = typeof value !== "object", made = alone ? borne(spec, value) : undefined;
    if (made !== undefined) return made;
    if (typeof spec === "string") return checkedValue(spec, value, name, true);
    let refused;
    for (const form of forms(alone ? lists.sole(value) : value)) try {
      return checkedValue(spec, form, name, true);
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      refused ??= error;
    }
    throw refused;
  }
  const arriving = (step, name, value) => step.turns[name] ? lists.turn(step.turns[name], value)
    : step.unsure.has(name) && value != null && typeof value !== "object" ? borne(step.wants[name], value) ?? value : value;

  function spreads(spec, value, name) {
    if (!Array.isArray(value) && !lists.isPacked(value)) return false;
    const [item] = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i)).filter(item => item !== null);
    if (item === undefined) return false;
    try { return fitted(spec, item, name) !== undefined; } catch { return spreads(spec, item, name); }
  }

  function admit(step, name, value) {
    if (value === null || !step.unsure.has(name)) return value;
    const seen = typeof value === "object" ? step.seen[name] ??= new WeakMap() : null;
    let result = seen?.get(value);
    if (!result) {
      try {
        result = { value: fitted(step.wants[name], value, name) };
      } catch (error) {
        if (!(error instanceof TypeError)) throw error;
        const way = spreads(step.wants[name], value, name) ? " A Pick in between gives it one at a time." : "";
        result = { error: sentenceOf(step.labels[name], step.wants[name], value, way) };
      }
      seen?.set(value, result);
    }
    if (result.error) throw result.error;
    return result.value;
  }

  return {
    sameValues, buffers, extent, fail, trace, reason, strictly, emptyOutputs, portioned, plain, record, exactKeys, mapRecord, Print, settled,
    snapshot, sentenceOf, sentence, valueShape, common, checkedValue, valued, rowsOf, empties, tabled, flat, widthOf, roomOf, hand, longPorts, memberOf, bundler,
    checkedOutputs, admit, arriving, kept, sameValue, bulk, whole, wireValue,
  };
};
