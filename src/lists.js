(() => {
  "use strict";
  const LONG = 64, WIDE = 16, SHARED = 1024, KINDS = { string: -1, boolean: -2 }, MIXED = -3;
  const layouts = new Map(), plain = new Set([Object.prototype, null]);
  const holes = new WeakSet(), nests = new WeakSet(), views = new WeakMap(), owners = new WeakMap(), lent = new Map();
  const tables = new WeakMap(), values = new WeakMap(), columns = new WeakMap(), tokens = new WeakMap(), gaps = new WeakSet();

  const sizeOf = width => width > 0 ? width : 1;
  function room(length, width) {
    const size = length * sizeOf(width);
    return width < 0 ? new Array(length).fill() : new Float64Array(size < SHARED ? size : new SharedArrayBuffer(8 * size));
  }
  const empty = (data, width, i) => width < 0 || data.fill(NaN, i * sizeOf(width), (i + 1) * sizeOf(width));
  const bytes = ({ buffer, byteOffset, byteLength }) => new Uint8Array(buffer, byteOffset, byteLength);
  const same = (a, b) => a === b || a.length === b.length &&
    (Array.isArray(a) ? a.every((item, i) => item === b[i]) : !Array.isArray(b) && Buffer.compare(bytes(a), bytes(b)) === 0);

  function compile(fields, cols) {
    const bare = fields[0][0] === null, mark = fields.findIndex(([, width]) => width >= 0), tests = new Set(), cells = [];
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
    const clean = (x, kind) => kind === "number" ? x + " + 0" : x;
    const read = whole((x, place, kind) => (cells.push([x, place, kind]), place)), copy = whole((x, place, kind) => clean(x, kind));
    const check = test => (bare ? "" : `if (x === null || typeof x !== "object" || !plain.has(Object.getPrototypeOf(x))) return false;
      let n = 0; for (const name in x) n++; if (n !== ${fields.length}) return false;`) + `if (!(${[...tests, ...cells.map(test)].join(" && ")})) return false;`;
    const fits = check(([x, , kind]) => kind === "number" ? `Number.isFinite(${x})` : `typeof ${x} === "${kind}"`);
    const there = mark < 0 ? "true" : `c${mark}[i * ${sizeOf(fields[mark][1])}] < Infinity`;
    const store = `${fits} ${cells.map(([x, place, kind]) => `${place} = ${clean(x, kind)};`).join(" ")}`, equal = check(([x, place]) => `${x} === ${place}`);
    const same = ([, place, kind]) => (theirs => kind === "number" ? `Object.is(${place}, ${theirs})` : `${place} === ${theirs}`)(place.replace("c", "d").replace("[i", "[j"));
    const own = name => `const ${fields.map((_, f) => `${name}${f} = ${name}[${f}]`)};`;
    return new Function("plain", `return {
      read(c, i) { ${own("c")} return ${there} ? ${read} : null; },
      same(c, i, d, j) { ${own("c")} ${own("d")} return ${cells.map(same).join(" && ")}; },
      copy(x) { ${fits} return ${copy}; },
      write(c, i, x) { ${own("c")} ${store} return true; },
      open(c, length) { ${own("c")} const list = new Array(length); for (let i = 0; i < length; i++) list[i] = ${there} ? ${read} : null; return list; },
      fill(c, list, skip) { ${own("c")} for (let i = 0; i < list.length; i++) { const x = list[i]; if (x === null && skip(i)) continue; ${store} } return true; },
      holds(c, list) { ${own("c")} for (let i = 0; i < list.length; i++) { const x = list[i]; if (x === null) { if (${there}) return false; continue; } ${equal} } return true; },
    }`)(plain);
  }

  function layoutOf(fields, cols = 0) {
    const key = JSON.stringify([fields, cols]);
    if (!layouts.has(key)) layouts.set(key, Object.freeze({
      fields, cols, bare: fields[0][0] === null, widths: fields.map(([, width]) => width), mark: fields.findIndex(([, width]) => width >= 0), ...compile(fields, cols),
    }));
    return layouts.get(key);
  }
  const bares = new Map();
  function bareOf(width, cols = 0) {
    const key = width * (WIDE + 1) + cols;
    if (!bares.has(key)) bares.set(key, layoutOf([[null, width]], cols));
    return bares.get(key);
  }

  const widthOf = x => typeof x === "number" ? 0 : Array.isArray(x) ? x.length && x.length <= WIDE ? x.length : MIXED : KINDS[typeof x] ?? MIXED;

  function layoutFor(item) {
    if (typeof item === "number") return bareOf(0);
    if (item === null || typeof item !== "object") return;
    if (Array.isArray(item)) {
      const rows = item.length, deep = Array.isArray(item[0]), cols = deep ? item[0].length : 0;
      return rows && rows <= WIDE && cols <= WIDE && (!deep || cols) ? bareOf(rows * (cols || 1), cols) : undefined;
    }
    const fields = Object.keys(item).map(name => [name, widthOf(item[name])]);
    return fields.every(([name, width]) => width !== MIXED && name !== "__proto__") && fields.some(([, width]) => width >= 0) ? layoutOf(fields) : undefined;
  }

  class Packed {
    constructor(columns, layout, length, holed) {
      this.columns = columns;
      this.layout = layout;
      this.length = length;
      if (holed) holes.add(this);
      Object.freeze(this);
    }
    at(i) {
      return this.layout.read(this.columns, i);
    }
    first() {
      let i = 0;
      while (this.at(i) === null) i++;
      return this.at(i);
    }
    column(name) {
      const f = this.layout.fields.findIndex(field => field[0] === name && field[1] < 1);
      return f < 0 ? null : this.columns[f];
    }
    only(names) {
      const { columns, layout: { fields }, length } = this;
      if (fields.length === names.length && fields.every(([name], i) => name === names[i])) return this;
      const chosen = names.map(name => fields.findIndex(([known]) => known === name));
      return packed(chosen.map(f => [...fields[f], columns[f]]), length, holes.has(this));
    }
    open() {
      const list = this.layout.open(this.columns, this.length);
      if (holes.has(this)) holes.add(list);
      return list;
    }
    holds(list) {
      return list.length === this.length && this.layout.holds(this.columns, list);
    }
    equals(other) {
      if (other.layout !== this.layout) return !this.layout.bare && !other.layout.bare && this.holds(other.open());
      return other.length === this.length && this.columns.every((column, c) => same(column, other.columns[c]));
    }
    matches(i, other, j) {
      return this.layout.same(this.columns, i, other.columns, j);
    }
  }

  const isPacked = value => value instanceof Packed;
  const isHoled = value => value !== null && typeof value === "object" && holes.has(value);
  const isNested = value => value !== null && typeof value === "object" && nests.has(value);

  function pack(list, empties = holes.has(list)) {
    const { length } = list;
    if (length < LONG) return;
    const owner = owners.get(list);
    if (owner?.holds(list)) return owner;
    const layout = layoutFor(list[0] ?? list.find(item => item !== null));
    if (!layout) return;
    const { columns, skip, done } = grow(layout, length);
    return layout.fill(columns, list, i => empties && skip(i)) ? done() : undefined;
  }

  const kindOf = item => layoutFor(item) ?? (KINDS[typeof item] && bareOf(KINDS[typeof item]));

  function grow(layout, length) {
    const { widths, mark } = layout, columns = widths.map(width => room(length, width));
    let holed = false;
    const skip = i => {
      holed = true;
      if (mark < 0) columns[0][i] = null;
      else columns.forEach((column, c) => empty(column, widths[c], i));
      return true;
    };
    return {
      columns, layout, skip,
      done: () => mark < 0 || holed && !columns[mark].some(x => x === x) ? seal(layout.open(columns, length)) : new Packed(columns, layout, length, holed),
    };
  }

  function adopt(list, prior) {
    if (!isPacked(list) || !isPacked(prior) || list.layout !== prior.layout || list.length !== prior.length) return list;
    const columns = list.columns.map((column, c) => same(column, prior.columns[c]) ? prior.columns[c] : column);
    if (columns.every((column, c) => column === prior.columns[c])) return prior;
    return columns.every((column, c) => column === list.columns[c]) ? list : new Packed(columns, list.layout, list.length, holes.has(list));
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

  function tabled(entries, length) {
    const points = {}, held = {};
    for (const [name, width, data] of entries) {
      points[name] = typeOf(width);
      held[name] = token(data, width);
    }
    return Object.freeze({ points: Object.freeze(points), columns: Object.freeze(held), length });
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
    if (isPacked(value)) {
      entries = value.layout.fields.map((field, f) => [...field, value.columns[f]]);
      if (holes.has(value)) for (const column of value.columns) gaps.add(column);
    } else {
      const names = new Set(value.flatMap(item => item ? Object.keys(item) : []));
      if (!value.some(Boolean)) for (const name of Object.keys(blanks)) names.add(name);
      entries = [...names].map(name => gathered(value, name, blanks[name] ?? 0));
    }
    return tell(value, tabled(entries, value.length));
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

  function packed(entries, length, holed = false) {
    const fields = entries.map(([name, width]) => [name, width]), columns = entries.map(([, , data]) => data);
    if (length >= LONG && fields.some(([, width]) => width >= 0) && entries.every(([, width, data]) => width !== MIXED && (holed || !gaps.has(data))))
      return new Packed(columns, layoutOf(fields), length, holed);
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

  function solid(value) {
    if (value === null || typeof value !== "object" || Object.isFrozen(value)) return;
    for (const name in value) solid(value[name]);
    Object.freeze(value);
  }

  function seal(list) {
    list.forEach(solid);
    return Object.freeze(mark(list));
  }
  const gather = list => pack(list, true) ?? seal(list);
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

  function settle() {
    if (!lent.size) return true;
    let whole = true;
    for (const [packed, list] of lent) {
      if (packed.holds(list)) continue;
      views.delete(packed);
      whole = false;
    }
    lent.clear();
    return whole;
  }

  function view(values, give, names = Object.keys(values)) {
    let copy;
    for (const name of names) {
      const value = values[name], given = give(value, name);
      if (given !== value) (copy ??= { ...values })[name] = given;
    }
    return copy ? Object.freeze(copy) : values;
  }

  return {
    LONG, isPacked, isHoled, isNested, bytes, pack, adopt, mark, seal, gather, grow, layoutFor, kindOf, at, matches, equal, open, lend, settle, view, table,
    bare: values => view(values, open),
    load: ({ columns, fields, cols, length, holed }) => new Packed(columns, layoutOf(fields, cols), length, holed),
    send: value => ({ columns: value.columns, fields: value.layout.fields, cols: value.layout.cols, length: value.length, holed: holes.has(value) }),
    sizeOf: ({ columns }, each) => columns.reduce((sum, column) => sum + (column.byteLength ?? column.reduce((sum, item) => sum + each(item), 0)), 0),
    tell, tableOf: value => values.get(value),
    read: (made, name) => columns.get(made.columns[name]).slice(),
    columnOf: value => columns.get(value),
    copied, isTable: value => values.has(value),
    build: (entries, length) => tell(packed(entries, length), tabled(entries, length)),
  };
})()
