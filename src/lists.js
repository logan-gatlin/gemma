export default (weaver, written) => {
  "use strict";
  const LONG = 64, WIDE = 16, SHARED = 1024, TURNS = 16, GLANCE = 256, KINDS = { string: -1, boolean: -2 }, MIXED = -3;
  const layouts = new Map(), plain = new Set([Object.prototype, null]);
  const holes = new WeakSet(), nests = new WeakSet(), views = new WeakMap(), owners = new WeakMap(), lent = new Map(), sure = new Set(), proven = new WeakMap();
  const tables = new WeakMap(), values = new WeakMap(), columns = new WeakMap(), tokens = new WeakMap(), gaps = new WeakSet(), alone = new WeakMap();

  const sizeOf = width => width > 0 ? width : 1;
  function room(length, width) {
    const size = length * sizeOf(width);
    return width < 0 ? new Array(length).fill() : new Float64Array(size < SHARED ? size : new SharedArrayBuffer(8 * size));
  }
  const none = x => x === undefined || x !== x;
  const empty = (data, width, i, loose) => width < 0 ? data[i] = loose ? null : undefined : data.fill(loose ? Infinity : NaN, i * sizeOf(width), (i + 1) * sizeOf(width));
  const bytes = ({ buffer, byteOffset, byteLength }) => new Uint8Array(buffer, byteOffset, byteLength);
  function apart(a, b) {
    for (let i = 0; i < 8 && i < a.length; i++) if (a[i] !== b[i] && a[i] === a[i]) return true;
    return false;
  }
  const same = (a, b) => a === b || !a.desk && !b.desk && a.length === b.length && !apart(a, b) &&
    (Array.isArray(a) ? a.every((item, i) => item === b[i]) : !Array.isArray(b) && Buffer.compare(bytes(a), bytes(b)) === 0);

  const opened = new WeakMap();
  function numbersOf(data, width) {
    if (!data.desk) return data;
    if (!opened.has(data)) {
      const given = data.read(), numbers = room(given.length / sizeOf(width), width);
      for (let i = 0; i < given.length; i++) numbers[i] = given[i] * 0 === 0 ? given[i] + 0 : 0;
      opened.set(data, numbers);
    }
    return opened.get(data);
  }

  function compile(fields, cols, loose) {
    const bare = fields[0][0] === null, tests = new Set(), cells = [];
    function row(x, n, part) {
      tests.add(`Array.isArray(${x}) && ${x}.length === ${n}`);
      return `[${Array.from({ length: n }, (_, k) => part(`${x}[${k}]`, k))}]`;
    }
    function whole(cell) {
      const parts = fields.map(([name, width], f) => {
        const x = bare ? "x" : `x[${JSON.stringify(name)}]`, at = k => `c${f}[i * ${width} + ${k}]`;
        if (width <= 0) return cell(x, `c${f}[i]`, ["number", "string", "boolean"][-width]);
        return cols ? row(x, width / cols, (x, r) => row(x, cols, (x, k) => cell(x, at(r * cols + k), "number"))) : row(x, width, (x, k) => cell(x, at(k), "number"));
      });
      return bare ? parts[0] : `{ ${fields.map(([name], f) => `${JSON.stringify(name)}: ${parts[f]}`)} }`;
    }
    const clean = (x, kind, empty) => (value => loose ? `(${x} === null ? ${empty} : ${value})` : value)(kind === "number" ? x + " + 0" : x);
    const out = (place, kind) => !loose ? place : kind === "number" ? `(${place} === ${place} ? ${place} : null)` : `(${place} ?? null)`;
    const read = whole((x, place, kind) => (cells.push([x, place, kind]), out(place, kind))), copy = whole((x, place, kind) => clean(x, kind, "null"));
    const check = test => (bare ? "" : `if (x === null || typeof x !== "object" || !plain.has(Object.getPrototypeOf(x))) return false;
      let n = 0; for (const name in x) n++; if (n !== ${fields.length}) return false;`) + `if (!(${[...tests, ...cells.map(test)].join(" && ")})) return false;`;
    const fits = check(([x, , kind]) => `(${loose ? `${x} === null || ` : ""}${kind === "number" ? `Number.isFinite(${x})` : `typeof ${x} === "${kind}"`})`);
    const first = `c0[i * ${sizeOf(fields[0][1])}]`, text = fields[0][1] < 0;
    const there = loose ? `${first} !== ${text ? null : Infinity}` : text ? `${first} !== undefined` : `${first} === ${first}`;
    const store = `${fits} ${cells.map(([x, place, kind]) => `${place} = ${clean(x, kind, kind === "number" ? "NaN" : "undefined")};`).join(" ")}`, equal = check(([x, place, kind]) => `${x} === ${out(place, kind)}`);
    const theirs = place => place.replace("c", "d").replace("[i", "[j");
    const same = ([, place, kind]) => kind === "number" ? `Object.is(${place}, ${theirs(place)})` : `${place} === ${theirs(place)}`;
    const own = name => `const ${fields.map((_, f) => `${name}${f} = ${name}[${f}]`)};`;
    const make = weaver.weave(["plain"], `return {
      read(c, i) { ${own("c")} return ${there} ? ${read} : null; },
      same(c, i, d, j) { ${own("c")} ${own("d")} return ${cells.map(same).join(" && ")}; },
      move(c, i, d, j) { ${own("c")} ${own("d")} ${cells.map(([, place]) => `${place} = ${theirs(place)};`).join(" ")} return ${there}; },
      copy(x) { ${fits} return ${copy}; },
      write(c, i, x) { ${own("c")} ${store} return true; },
      open(c, length) { ${own("c")} const list = new Array(length); for (let i = 0; i < length; i++) list[i] = ${there} ? ${read} : null; return list; },
      fill(c, list, skip) { ${own("c")} for (let i = 0; i < list.length; i++) { const x = list[i]; if (x === null && skip(i)) continue; ${store} } return true; },
      holds(c, list, from = 0, to = list.length) { ${own("c")} for (let i = from; i < to; i++) { const x = list[i]; if (x === null) { if (${there}) return false; continue; } ${equal} } return true; },
    }`);
    return make ? make(plain) : weaver.cells({ fields, cols, loose, plain, sizeOf });
  }

  function layoutOf(fields, cols = 0, loose = false) {
    const key = JSON.stringify([fields, cols, loose]);
    if (!layouts.has(key)) {
      if (layouts.size >= 1000) for (const [key, { bare }] of layouts) if (!bare) layouts.delete(key);
      layouts.set(key, Object.freeze({
        key, fields, cols, loose, bare: fields[0][0] === null, widths: fields.map(([, width]) => width), ...compile(fields, cols, loose),
      }));
    }
    return layouts.get(key);
  }
  const bares = new Map();
  function bareOf(width, cols = 0) {
    const key = width * (WIDE + 1) + cols;
    if (!bares.has(key)) bares.set(key, layoutOf([[null, width]], cols));
    return bares.get(key);
  }

  const widthOf = x => typeof x === "number" ? 0 : Array.isArray(x) ? x.length && x.length <= WIDE ? x.length : MIXED : KINDS[typeof x] ?? MIXED;

  const packs = fields => fields.length && fields.every(([name, width]) => width !== MIXED && name !== "__proto__");

  function layoutFor(item) {
    if (item === null || typeof item !== "object") return widthOf(item) === MIXED ? undefined : bareOf(widthOf(item));
    if (Array.isArray(item)) {
      const rows = item.length, deep = Array.isArray(item[0]), cols = deep ? item[0].length : 0;
      return rows && rows <= WIDE && cols <= WIDE && (!deep || cols) ? bareOf(rows * (cols || 1), cols) : undefined;
    }
    const fields = Object.keys(item).map(name => [name, widthOf(item[name])]);
    return packs(fields) ? layoutOf(fields) : undefined;
  }

  function looseFor(list, item) {
    if (item === null || typeof item !== "object" || Array.isArray(item)) return;
    const fields = Object.keys(item).map(name => [name, widthOf(list.find(item => (item?.[name] ?? null) !== null)?.[name] ?? "")]);
    return packs(fields) && fields.every(([, width]) => width <= 0) ? layoutOf(fields, 0, true) : undefined;
  }

  class Packed {
    #columns;
    constructor(held, layout, length, holed) {
      this.held = held;
      this.layout = layout;
      this.length = length;
      this.far = held.some(column => column.desk);
      if (!this.far) this.#columns = held;
      if (holed) holes.add(this);
      Object.freeze(this);
    }
    get columns() {
      return this.#columns ??= this.held.map((column, f) => numbersOf(column, this.layout.widths[f]));
    }
    at(i) {
      return this.layout.read(this.columns, i);
    }
    kinds() {
      if (this.far) return [[0, this.layout.read(this.held.map((column, f) => column.desk ? new Float64Array(sizeOf(this.layout.widths[f])) : column), 0)]];
      return this.places().map(i => [i, this.at(i)]);
    }
    get rows() {
      return this.layout.rows ? this.columns[0] : null;
    }
    places() {
      if (!this.layout.loose) {
        let i = 0;
        while (this.at(i) === null) i++;
        return [i];
      }
      return [...new Set(this.columns.flatMap(column => [column.findIndex(none), column.findIndex(x => !none(x) && x !== null && x !== Infinity)]))].filter(i => i >= 0);
    }
    column(name) {
      const f = this.layout.fields.findIndex(field => field[0] === name && field[1] < 1);
      return f < 0 || this.layout.loose && holes.has(this) ? null : numbersOf(this.held[f], 0);
    }
    only(names) {
      const { held, layout: { fields, loose }, length } = this;
      if (fields.length === names.length && fields.every(([name], i) => name === names[i])) return this;
      const chosen = names.map(name => fields.findIndex(([known]) => known === name));
      return packed(chosen.map(f => [...fields[f], held[f]]), length, holes.has(this), loose);
    }
    open() {
      const list = this.layout.open(this.columns, this.length);
      if (holes.has(this)) holes.add(list);
      return list;
    }
    holds(list, from, to) {
      return list.length === this.length && this.layout.holds(this.columns, list, from, to);
    }
    equals(other) {
      if (!this.rows && other.rows) return other.equals(this);
      if (this.rows || other.layout !== this.layout) return !this.far && !other.far && !this.layout.bare && !other.layout.bare && this.holds(other.rows ?? other.open());
      return other.length === this.length && this.held.every((column, c) => same(column, other.held[c]));
    }
    matches(i, other, j) {
      return this.layout.same(this.columns, i, other.columns, j);
    }
  }

  const isPacked = value => value instanceof Packed;
  const isHoled = value => value !== null && typeof value === "object" && holes.has(value);
  const isNested = value => value !== null && typeof value === "object" && nests.has(value);

  function pack(list, empties = holes.has(list), more = () => []) {
    const { length } = list;
    if (length < LONG) return;
    const owner = owners.get(list);
    if (owner && (sure.has(list) || owner.holds(list))) return owner;
    const first = list[0] ?? list.find(item => item !== null);
    function filled(layout) {
      if (!layout) return;
      const { columns, skip, done } = grow(layout, length);
      return layout.fill(columns, list, i => empties && skip(i)) ? done() : undefined;
    }
    let made = filled(layoutFor(first)) ?? filled(looseFor(list, first));
    if (!made && first != null) for (const layout of more(list)) made ??= filled(layout);
    return made;
  }

  function again(value, layout, wide) {
    const { columns, skip, done } = grow(layout, value.length), list = value.rows ?? value.open();
    if (layout.fill(columns, list, skip, wide)) return !value.rows && layout.holds(columns, list) ? value : done();
  }

  function grow(layout, length) {
    const { widths, loose } = layout, columns = widths.map(width => room(length, width));
    let holed = false;
    const skip = i => {
      holed = true;
      for (let c = 0; c < columns.length; c++) empty(columns[c], widths[c], i, loose);
      return true;
    };
    return {
      columns, layout, skip,
      done: () => holed && (!loose || layout.rows) && columns[0].every(x => none(x) || x === null) ? nulls(length) : new Packed(columns, layout, length, holed),
    };
  }

  function adopt(list, prior) {
    if (!isPacked(list) || !isPacked(prior) || list.layout !== prior.layout || list.length !== prior.length) return list;
    if (list.rows) return list.equals(prior) ? prior : list;
    const columns = list.held.map((column, c) => same(column, prior.held[c]) ? prior.held[c] : column);
    if (columns.every((column, c) => column === prior.held[c])) return prior;
    return columns.every((column, c) => column === list.held[c]) ? list : new Packed(columns, list.layout, list.length, holes.has(list));
  }

  let serial = 0;
  class Column {
    constructor(data, width) {
      this.id = ++serial;
      columns.set(this, data);
      tokens.set(data, this);
      this.width = width;
      Object.freeze(this);
    }
  }
  const token = (data, width) => tokens.get(data) ?? new Column(data, width);
  const typeOf = width => width > 0 ? Object.freeze({ length: width, items: "number", vector: true }) : ["number", "string", "boolean", "any"][-width];

  function tabled(entries, length, box) {
    const points = {}, held = {};
    for (const [name, width, data] of entries) {
      points[name] = typeOf(width);
      held[name] = token(data, width);
    }
    return Object.freeze({ points: Object.freeze(points), columns: Object.freeze(held), length, ...(box && { box }) });
  }

  function gathered(list, name, blank, width) {
    if (width === undefined) {
      const widths = new Set(list.filter(item => item?.[name] !== undefined).map(item => widthOf(item[name])));
      width = widths.size > 1 ? MIXED : widths.size ? widths.values().next().value : blank;
    }
    const data = room(list.length, width), write = width === MIXED ? ([data], i, x) => { data[i] = x; return true; } : bareOf(width).write;
    for (let i = 0; i < list.length; i++) {
      const x = list[i]?.[name];
      if (x === undefined) {
        gaps.add(data);
        empty(data, width, i);
      } else if (!write([data], i, x)) return gathered(list, name, blank, MIXED);
    }
    return [name, width, data];
  }

  function table(value, blanks) {
    if (tables.has(value)) return tables.get(value);
    let entries;
    if (isPacked(value) && !value.rows && !(value.layout.loose && holes.has(value))) {
      entries = value.layout.fields.map((field, f) => [...field, value.held[f]]);
      if (value.layout.loose) for (const column of value.held) if (column.some(none)) gaps.add(column);
      if (holes.has(value)) for (const column of value.held) gaps.add(column);
    } else {
      const list = isPacked(value) ? value.open() : value, names = new Set(list.flatMap(item => item ? Object.keys(item) : []));
      if (!list.some(Boolean)) for (const name of Object.keys(blanks)) names.add(name);
      entries = [...names].map(name => gathered(list, name, blanks[name] ?? 0));
    }
    return tell(value, tabled(entries, value.length));
  }

  function columnOf(value, name, type = "any") {
    if (!isPacked(value) || value.rows) return isPacked(value) || Array.isArray(value) ? pluck(value, name, type) : null;
    const { held, layout: { bare, fields, loose }, length } = value, holed = holes.has(value), f = fields.findIndex(([known]) => known === name);
    if (bare || f < 0) return null;
    const width = fields[f][1];
    if (width > 0 || type !== "any" && typeOf(width) !== type || loose && holed) return pluck(value, name, type);
    const data = numbersOf(held[f], width);
    if (!alone.has(data)) alone.set(data, data.every(none) ? null : new Packed(Object.freeze([data]), bareOf(width), length, (loose || holed) && data.some(none)));
    return alone.get(data);
  }

  function pluck(value, name, type) {
    const { rows } = value, column = Array.from({ length: value.length }, (_, i) => {
      const item = rows ? rows[i] : at(value, i), x = item && typeof item === "object" && !Array.isArray(item) && Object.hasOwn(item, name) ? item[name] : null;
      return type === "any" || typeof x === type ? x : null;
    });
    return column.some(x => x !== null) ? gather(column) : null;
  }

  function tell(value, made) {
    tables.set(value, made);
    values.set(made, value);
    return made;
  }

  function copied(given, width) {
    const size = sizeOf(width), data = room(given.length / size, width);
    let off = 0;
    for (let i = 0; i < given.length; i++) {
      const x = given[i];
      data[i] = x + 0;
      off += x * 0;
    }
    if (off === off) return data;
    for (let i = 0; i < data.length; i += size) {
      const row = data.subarray(i, i + size);
      if (!row.every(Number.isNaN) && !row.every(Number.isFinite)) return;
    }
    gaps.add(data);
    return data;
  }

  function numbers(given) {
    const data = copied(given, 0);
    if (data && !gaps.has(data)) return data.length < LONG ? Object.freeze(Array.from(data)) : new Packed([data], bareOf(0), data.length);
  }

  function packed(entries, length, holed = false, loose = false) {
    const fields = entries.map(([name, width]) => [name, width]), columns = entries.map(([, , data]) => data), far = columns.some(column => column.desk);
    if ((far || length >= LONG) && fields.length && entries.every(([, width, data]) => width !== MIXED && (holed || !gaps.has(data))))
      return new Packed(columns, layoutOf(fields, 0, loose), length, holed);
    if (far) return packed(entries.map(([name, width, data]) => [name, width, numbersOf(data, width)]), length, holed, loose);
    const gappy = entries.filter(([, , data]) => holed || gaps.has(data));
    const list = Array.from({ length }, (_, i) => {
      const item = {};
      for (const [name, width, data] of entries) {
        const at = i * sizeOf(width), x = data[at];
        if (gappy.length && (width < 0 ? x === undefined : x !== x)) continue;
        item[name] = width > 0 ? Object.freeze([...data.subarray(at, at + width)]) : x;
      }
      return Object.keys(item).length ? Object.freeze(item) : null;
    });
    return pack(mark(list)) ?? Object.freeze(list);
  }

  function mark(list) {
    for (const item of list) {
      if (item === null) holes.add(list);
      else if (Array.isArray(item) || isPacked(item)) {
        if (holes.has(item)) holes.add(list);
        if (isPacked(item) || nests.has(item)) nests.add(list);
      }
    }
    return list;
  }

  function freezeTree(value) {
    if (value === null || typeof value !== "object" || Object.isFrozen(value)) return value;
    for (const child of Array.isArray(value) ? value : Object.values(value)) freezeTree(child);
    return Object.freeze(value);
  }

  function seal(list) {
    list.forEach(freezeTree);
    return Object.freeze(mark(list));
  }
  const soles = new WeakMap();
  function sole(value) {
    if (typeof value !== "object") return Object.freeze([value]);
    if (!soles.has(value)) soles.set(value, seal([value]));
    return soles.get(value);
  }
  const turned = { flat: new WeakMap(), number: new WeakMap(), text: new WeakMap() };
  const single = { flat: value => value, number: value => typeof value === "boolean" ? Number(value) : value, text: value => typeof value === "number" ? written(value) : value };
  function turn(way, value) {
    if (!Array.isArray(value) && !isPacked(value)) return single[way](value);
    const made = turned[way];
    if (!made.has(value)) made.set(value, way === "flat" ? flattened(value) : turnedEach(way, value));
    return made.get(value);
  }
  function turnedEach(way, value) {
    if (isPacked(value) && !value.rows && (!value.layout.bare || value.layout.widths[0] > 0)) return value;
    const list = isPacked(value) ? value.open() : value, made = list.map(item => turn(way, item));
    return made.every((item, i) => item === list[i]) ? value : gather(made);
  }
  function flattened(value) {
    if (value.length === 3 && Array.isArray(value) && value.every(Number.isFinite)) return Object.freeze(value.slice(0, 2));
    const list = isPacked(value) ? value : pack(value) ?? value;
    if (!isPacked(list)) return seal(list.map(item => turn("flat", item)));
    if (list.layout !== bareOf(3)) return value;
    const { columns: [from], length } = list, to = room(length, 2);
    for (let i = 0; i < length; i++) to[2 * i] = from[3 * i], to[2 * i + 1] = from[3 * i + 1];
    return new Packed([to], bareOf(2), length, holes.has(list));
  }
  const blanks = new Map();
  function nulls(length) {
    if (!blanks.has(length)) {
      if (blanks.size > 7) blanks.clear();
      blanks.set(length, seal(new Array(length).fill(null)));
    }
    return blanks.get(length);
  }
  const gather = list => pack(list, true) ?? (list.length >= LONG && list.every(item => item === null) ? nulls(list.length) : seal(list));
  const at = (list, i) => (isPacked(list) ? list.at(i) : list?.[i]) ?? null;
  const matches = (a, i, b, j, same) =>
    a === b && i === j || (isPacked(a) && isPacked(b) && a.layout === b.layout ? a.matches(i, b, j) : same(at(a, i), at(b, j)));

  function equal(a, b) {
    if (!isPacked(a)) [a, b] = [b, a];
    return isPacked(b) ? a.equals(b) : Array.isArray(b) && a.holds(b);
  }

  function nest(value, each) {
    const list = value.map(each);
    if (holes.has(value)) holes.add(list);
    return Object.freeze(list);
  }

  function open(value) {
    return isPacked(value) ? value.open() : isNested(value) ? nest(value, open) : value;
  }

  const solids = new WeakMap();
  function solid(value) {
    if (!isPacked(value) || !value.rows) return value;
    if (!solids.has(value)) solids.set(value, seal(value.open()));
    return solids.get(value);
  }

  function lend(value) {
    if (isPacked(value)) {
      let list = views.get(value);
      if (!list) {
        views.set(value, list = value.open());
        owners.set(list, value);
      }
      lent.set(value, list);
      return list;
    }
    if (!isNested(value)) return value;
    const list = nest(value, lend), old = views.get(value);
    if (old && list.every((item, i) => item === old[i])) return old;
    views.set(value, list);
    return list;
  }

  function intact(packed, list, reader) {
    const { length } = packed, all = () => packed.holds(list) && !!sure.add(list);
    if (length <= GLANCE || !reader) return all();
    if (!proven.has(list)) proven.set(list, { from: 0, readers: new WeakSet() });
    const known = proven.get(list), { from, readers } = known;
    if (!readers.has(reader)) return !!readers.add(reader) && all();
    const to = Math.min(length, from + Math.max(GLANCE, Math.ceil(length / TURNS)));
    known.from = to % length;
    return packed.holds(list, from, to);
  }

  function settle(reader) {
    sure.clear();
    if (!lent.size) return true;
    let whole = true;
    for (const [packed, list] of lent) {
      if (intact(packed, list, reader)) continue;
      views.delete(packed);
      whole = false;
    }
    lent.clear();
    return whole;
  }

  function view(values, give, names = Object.keys(values), late = () => false) {
    let copy;
    for (const name of names) {
      const value = values[name];
      if (isPacked(value) && !value.layout.bare && late(name)) {
        let given;
        Object.defineProperty(copy ??= { ...values }, name, { get: () => given ??= give(value, name), enumerable: true });
        continue;
      }
      const given = give(value, name);
      if (given !== value) (copy ??= { ...values })[name] = given;
    }
    return copy ? Object.freeze(copy) : values;
  }

  return {
    LONG, freezeTree, isPacked, isHoled, isNested, isMarked: value => holes.has(value) || nests.has(value), bytes, pack, again, solid, adopt, mark, seal, sole, turn, gather, grow, layoutFor, at, matches, equal, same, open, lend, settle, view, table, columnOf,
    bare: values => view(values, open),
    load: ({ columns, fields, cols, loose, length, holed }) => new Packed(columns, layoutOf(fields, cols, loose), length, holed),
    send: value => ({ columns: value.held, fields: value.layout.fields, cols: value.layout.cols, loose: value.layout.loose, length: value.length, holed: holes.has(value) }),
    sizeOf: ({ held }, each) => held.reduce((sum, column) => sum + (column.byteLength ?? column.reduce((sum, item) => sum + each(item), 0)), 0),
    tell, tableOf: value => values.get(value),
    read: (made, name) => numbersOf(columns.get(made.columns[name]), made.columns[name].width).slice(),
    dataOf: value => columns.get(value),
    numbersOf, tokenOf: data => tokens.get(data),
    far(value) { return (isPacked(value) ? value : values.get(value)).held?.filter(column => column.desk) ?? []; },
    copied, numbers, isTable: value => values.has(value),
    build: (entries, length, box) => tell(packed(entries, length), tabled(entries, length, box)),
  };
};
