import type { Bounds, Kind } from "../libraries/core/index.ts";
import type { Cells, Copied, Copying, Far, Field, Layout, Near, Strip, Weaver } from "./types.ts";

type Row = readonly [name: string, width: number, data: Strip];
type Cell = readonly [x: string, place: string, kind: string];
interface Column { readonly id: number; readonly width: number }
interface Table { readonly points: Readonly<Record<string, Kind>>; readonly columns: Readonly<Record<string, Column>>; readonly length: number; readonly box?: Bounds }
interface Sent { readonly columns: readonly Strip[]; readonly fields: readonly Field[]; readonly cols: number; readonly loose: boolean; readonly length: number; readonly holed: boolean }

export default (weaver: Weaver) => {
  "use strict";
  const LONG = 64, WIDE = 16, SHARED = 1024, TURNS = 16, GLANCE = 256, KINDS: Readonly<Record<string, number>> = { string: -1, boolean: -2 }, MIXED = -3;
  type List = Packed | readonly unknown[];
  interface Proof { from: number; readonly readers: WeakSet<object> }
  const layouts = new Map<string, Copied>(), plain: ReadonlySet<object | null> = new Set([Object.prototype, null]);
  const holes = new WeakSet(), nests = new WeakSet(), views = new WeakMap<object, readonly unknown[]>(), owners = new WeakMap<object, Packed>(), lent = new Map<Packed, readonly unknown[]>(), sure = new Set<readonly unknown[]>(), proven = new WeakMap<object, Proof>();
  const tables = new WeakMap<object, Table>(), values = new WeakMap<object, List>(), columns = new WeakMap<Column, Strip>(), tokens = new WeakMap<Strip, Column>(), gaps = new WeakSet(), alone = new WeakMap<Cells, Packed | null>();

  const sizeOf = (width: number) => width > 0 ? width : 1;
  function room(length: number, width: number): Near {
    const size = length * sizeOf(width);
    return width < 0 ? new Array<unknown>(length).fill(undefined) : size < SHARED ? new Float64Array(size) : new Float64Array(new SharedArrayBuffer(8 * size));
  }
  const none = (x: unknown) => x === undefined || x !== x;
  const empty = (data: Cells, width: number, i: number, loose = false) => Array.isArray(data) ? data[i] = loose ? null : undefined : data.fill(loose ? Infinity : NaN, i * sizeOf(width), (i + 1) * sizeOf(width));
  const bytes = ({ buffer, byteOffset, byteLength }: ArrayBufferView) => new Uint8Array(buffer, byteOffset, byteLength);
  function apart(a: Near, b: Near) {
    for (let i = 0; i < 8 && i < a.length; i++) if (a[i] !== b[i] && a[i] === a[i]) return true;
    return false;
  }
  const same = (a: Strip, b: Strip) => a === b || !a.desk && !b.desk && a.length === b.length && !apart(a, b) &&
    (Array.isArray(a) ? a.every((item, i) => item === b[i]) : !Array.isArray(b) && Buffer.compare(bytes(a), bytes(b)) === 0);

  const opened = new WeakMap<Strip, Near>();
  function numbersOf(data: Strip, width: number) {
    if (!data.desk) return data;
    let numbers = opened.get(data);
    if (!numbers) {
      const given = data.read();
      numbers = room(given.length / sizeOf(width), width);
      for (let i = 0; i < given.length; i++) numbers[i] = given[i] * 0 === 0 ? given[i] + 0 : 0;
      opened.set(data, numbers);
    }
    return numbers;
  }

  function compile(fields: readonly Field[], cols: number, loose: boolean): Copying {
    const bare = fields[0][0] === null, tests = new Set<string>(), cells: Cell[] = [];
    function row(x: string, n: number, part: (x: string, i: number) => string) {
      tests.add(`Array.isArray(${x}) && ${x}.length === ${n}`);
      return `[${Array.from({ length: n }, (_, k) => part(`${x}[${k}]`, k))}]`;
    }
    function whole(cell: (...about: Cell) => string) {
      const parts = fields.map(([name, width], f) => {
        const x = bare ? "x" : `x[${JSON.stringify(name)}]`, at = (k: number) => `c${f}[i * ${width} + ${k}]`;
        if (width <= 0) return cell(x, `c${f}[i]`, ["number", "string", "boolean"][-width]);
        return cols ? row(x, width / cols, (x, r) => row(x, cols, (x, k) => cell(x, at(r * cols + k), "number"))) : row(x, width, (x, k) => cell(x, at(k), "number"));
      });
      return bare ? parts[0] : `{ ${fields.map(([name], f) => `${JSON.stringify(name)}: ${parts[f]}`)} }`;
    }
    const clean = (x: string, kind: string, empty: string) => ((value: string) => loose ? `(${x} === null ? ${empty} : ${value})` : value)(kind === "number" ? x + " + 0" : x);
    const out = (place: string, kind: string) => !loose ? place : kind === "number" ? `(${place} === ${place} ? ${place} : null)` : `(${place} ?? null)`;
    const read = whole((x, place, kind) => (cells.push([x, place, kind]), out(place, kind))), copy = whole((x, _, kind) => clean(x, kind, "null"));
    const check = (test: (cell: Cell) => string) => (bare ? "" : `if (x === null || typeof x !== "object" || !plain.has(Object.getPrototypeOf(x))) return false;
      let n = 0; for (const name in x) n++; if (n !== ${fields.length}) return false;`) + `if (!(${[...tests, ...cells.map(test)].join(" && ")})) return false;`;
    const fits = check(([x, , kind]) => `(${loose ? `${x} === null || ` : ""}${kind === "number" ? `Number.isFinite(${x})` : `typeof ${x} === "${kind}"`})`);
    const first = `c0[i * ${sizeOf(fields[0][1])}]`, text = fields[0][1] < 0;
    const there = loose ? `${first} !== ${text ? null : Infinity}` : text ? `${first} !== undefined` : `${first} === ${first}`;
    const store = `${fits} ${cells.map(([x, place, kind]) => `${place} = ${clean(x, kind, kind === "number" ? "NaN" : "undefined")};`).join(" ")}`, equal = check(([x, place, kind]) => `${x} === ${out(place, kind)}`);
    const theirs = (place: string) => place.replace("c", "d").replace("[i", "[j");
    const same = ([, place, kind]: Cell) => kind === "number" ? `Object.is(${place}, ${theirs(place)})` : `${place} === ${theirs(place)}`;
    const own = (name: string) => `const ${fields.map((_, f) => `${name}${f} = ${name}[${f}]`)};`;
    const make = weaver.weave<(known: typeof plain) => Copying>(["plain"], `return {
      read(c, i) { ${own("c")} return ${there} ? ${read} : null; },
      same(c, i, d, j) { ${own("c")} ${own("d")} return ${cells.map(same).join(" && ")}; },
      move(c, i, d, j) { ${own("c")} ${own("d")} ${cells.map(([, place]) => `${place} = ${theirs(place)};`).join(" ")} return ${there}; },
      copy(x) { ${fits} return ${copy}; },
      write(c, i, x) { ${own("c")} ${store} return true; },
      open(c, length) { ${own("c")} const list = new Array(length); for (let i = 0; i < length; i++) list[i] = ${there} ? ${read} : null; return list; },
      fill(c, list, skip) { ${own("c")} for (let i = 0; i < list.length; i++) { const x = list[i]; if (x === null && skip(i)) continue; ${store} } return true; },
      holds(c, list, from = 0, to = list.length) { ${own("c")} for (let i = from; i < to; i++) { const x = list[i]; if (x === null) { if (${there}) return false; continue; } ${equal} } return true; },
    }`);
    return (make ? make(plain) : weaver.cells?.({ fields, cols, loose, plain, sizeOf })) as Copying;
  }

  function layoutOf(fields: readonly Field[], cols = 0, loose = false) {
    const key = JSON.stringify([fields, cols, loose]);
    let known = layouts.get(key);
    if (!known) {
      if (layouts.size >= 1000) for (const [key, { bare }] of layouts) if (!bare) layouts.delete(key);
      layouts.set(key, known = Object.freeze({
        key, fields, cols, loose, bare: fields[0][0] === null, widths: fields.map(([, width]) => width), ...compile(fields, cols, loose),
      }));
    }
    return known;
  }
  const bares = new Map<number, Copied>();
  function bareOf(width: number, cols = 0) {
    const key = width * (WIDE + 1) + cols;
    let known = bares.get(key);
    if (!known) bares.set(key, known = layoutOf([[null, width]], cols));
    return known;
  }

  const widthOf = (x: unknown) => typeof x === "number" ? 0 : Array.isArray(x) ? x.length && x.length <= WIDE ? x.length : MIXED : KINDS[typeof x] ?? MIXED;

  const packs = (fields: readonly Field[]) => fields.length && fields.every(([name, width]) => width !== MIXED && name !== "__proto__");

  function layoutFor(item: unknown): Copied | undefined {
    if (item === null || typeof item !== "object") return widthOf(item) === MIXED ? undefined : bareOf(widthOf(item));
    if (Array.isArray(item)) {
      const rows = item.length, deep = Array.isArray(item[0]), cols = deep ? item[0].length : 0;
      return rows && rows <= WIDE && cols <= WIDE && (!deep || cols) ? bareOf(rows * (cols || 1), cols) : undefined;
    }
    const fields = Object.entries(item).map(([name, part]): Field => [name, widthOf(part)]);
    return packs(fields) ? layoutOf(fields) : undefined;
  }

  function looseFor(list: readonly unknown[], item: unknown) {
    if (item === null || typeof item !== "object" || Array.isArray(item)) return;
    const rows = list as readonly (Record<string, unknown> | null)[];
    const fields = Object.keys(item).map((name): Field => [name, widthOf(rows.find(item => (item?.[name] ?? null) !== null)?.[name] ?? "")]);
    return packs(fields) && fields.every(([, width]) => width <= 0) ? layoutOf(fields, 0, true) : undefined;
  }

  class Packed {
    readonly held: readonly Strip[];
    readonly layout: Layout;
    readonly length: number;
    readonly far: boolean;
    #columns?: readonly Near[];
    constructor(held: readonly Strip[], layout: Layout, length: number, holed = false) {
      this.held = held;
      this.layout = layout;
      this.length = length;
      this.far = held.some(column => column.desk);
      if (!this.far) this.#columns = held as readonly Near[];
      if (holed) holes.add(this);
      Object.freeze(this);
    }
    get columns() {
      return this.#columns ??= this.held.map((column, f) => numbersOf(column, this.layout.widths[f]));
    }
    at(i: number) {
      return this.layout.read(this.columns, i);
    }
    kinds(): (readonly [i: number, item: unknown])[] {
      if (this.far) return [[0, this.layout.read(this.held.map((column, f) => column.desk ? new Float64Array(sizeOf(this.layout.widths[f])) : column), 0)]];
      return this.places().map(i => [i, this.at(i)]);
    }
    get rows() {
      const rows = this.layout.rows ? this.columns[0] : null;
      return Array.isArray(rows) ? rows : null;
    }
    places() {
      if (!this.layout.loose) {
        let i = 0;
        while (this.at(i) === null) i++;
        return [i];
      }
      return [...new Set(this.columns.flatMap(column => [column.findIndex(none), column.findIndex(x => !none(x) && x !== null && x !== Infinity)]))].filter(i => i >= 0);
    }
    column(name: string) {
      const f = this.layout.fields.findIndex(field => field[0] === name && field[1] < 1);
      return f < 0 || this.layout.loose && holes.has(this) ? null : numbersOf(this.held[f], 0);
    }
    only(names: readonly string[]) {
      const { held, layout: { fields, loose }, length } = this;
      if (fields.length === names.length && fields.every(([name], i) => name === names[i])) return this;
      const chosen = names.map(name => fields.findIndex(([known]) => known === name));
      return packed(chosen.map((f, i): Row => [names[i], fields[f][1], held[f]]), length, holes.has(this), loose);
    }
    open() {
      const list = this.layout.open(this.columns, this.length);
      if (holes.has(this)) holes.add(list);
      return list;
    }
    holds(list: readonly unknown[], from?: number, to?: number) {
      return list.length === this.length && this.layout.holds(this.columns, list, from, to);
    }
    equals(other: Packed): boolean {
      if (!this.rows && other.rows) return other.equals(this);
      if (this.rows || other.layout !== this.layout) return !this.far && !other.far && !this.layout.bare && !other.layout.bare && this.holds(other.rows ?? other.open());
      return other.length === this.length && this.held.every((column, c) => same(column, other.held[c]));
    }
    matches(i: number, other: Packed, j: number) {
      return this.layout.same(this.columns, i, other.columns, j);
    }
  }

  const isPacked = (value: unknown) => value instanceof Packed;
  const isHoled = (value: unknown) => value !== null && typeof value === "object" && holes.has(value);
  const isNested = (value: unknown): value is readonly unknown[] => value !== null && typeof value === "object" && nests.has(value);

  function pack(list: readonly unknown[], empties = holes.has(list), more: (list: readonly unknown[]) => Iterable<Layout | null> = () => []) {
    const { length } = list;
    if (length < LONG) return;
    const owner = owners.get(list);
    if (owner && (sure.has(list) || owner.holds(list))) return owner;
    const first = list[0] ?? list.find(item => item !== null);
    function filled(layout?: Layout | null) {
      if (!layout) return;
      const { columns, skip, done } = grow(layout, length);
      return layout.fill(columns, list, i => empties && skip(i)) ? done() : undefined;
    }
    let made = filled(layoutFor(first)) ?? filled(looseFor(list, first));
    if (!made && first != null) for (const layout of more(list)) made ??= filled(layout);
    return made;
  }

  function again(value: Packed, layout: Layout, wide?: boolean) {
    const { columns, skip, done } = grow(layout, value.length), list = value.rows ?? value.open();
    if (layout.fill(columns, list, skip, wide)) return !value.rows && layout.holds(columns, list) ? value : done();
  }

  function grow(layout: Layout, length: number) {
    const { widths, loose } = layout, columns = widths.map(width => room(length, width));
    let holed = false;
    const skip = (i: number) => {
      holed = true;
      for (let c = 0; c < columns.length; c++) empty(columns[c], widths[c], i, loose);
      return true;
    };
    return {
      columns, layout, skip,
      done: (): List => holed && (!loose || layout.rows) && columns[0].every(x => none(x) || x === null) ? nulls(length) : new Packed(columns, layout, length, holed),
    };
  }

  function adopt(list: unknown, prior: unknown) {
    if (!isPacked(list) || !isPacked(prior) || list.layout !== prior.layout || list.length !== prior.length) return list;
    if (list.rows) return list.equals(prior) ? prior : list;
    const columns = list.held.map((column, c) => same(column, prior.held[c]) ? prior.held[c] : column);
    if (columns.every((column, c) => column === prior.held[c])) return prior;
    return columns.every((column, c) => column === list.held[c]) ? list : new Packed(columns, list.layout, list.length, holes.has(list));
  }

  let serial = 0;
  class Token implements Column {
    readonly id: number;
    readonly width: number;
    constructor(data: Strip, width: number) {
      this.id = ++serial;
      columns.set(this, data);
      tokens.set(data, this);
      this.width = width;
      Object.freeze(this);
    }
  }
  const dataOf = (column: unknown) => columns.get(column as Column);
  const token = (data: Strip, width: number) => tokens.get(data) ?? new Token(data, width);
  const kinds = ["number", "string", "boolean", "any"].map(type => Object.freeze({ type }) as Kind);
  const typeOf = (width: number) => width > 0 ? Object.freeze({ type: "vector", items: kinds[0], length: width }) as Kind : kinds[-width];

  function tabled(entries: readonly Row[], length: number, box?: Bounds): Table {
    const points: Record<string, Kind> = {}, held: Record<string, Column> = {};
    for (const [name, width, data] of entries) {
      points[name] = typeOf(width);
      held[name] = token(data, width);
    }
    return Object.freeze({ points: Object.freeze(points), columns: Object.freeze(held), length, ...(box && { box }) });
  }

  function widthIn(list: readonly (Readonly<Record<string, unknown>> | null)[], name: string, blank: number) {
    const [width = blank, ...more] = new Set(list.filter(item => item?.[name] !== undefined).map(item => widthOf(item?.[name])));
    return more.length ? MIXED : width;
  }

  function gathered(list: readonly (Readonly<Record<string, unknown>> | null)[], name: string, blank: number, width = widthIn(list, name, blank)): Row {
    const data = room(list.length, width), write = width === MIXED ? ([data]: readonly Cells[], i: number, x: unknown) => { data[i] = x as number; return true; } : bareOf(width).write;
    for (let i = 0; i < list.length; i++) {
      const x = list[i]?.[name];
      if (x === undefined) {
        gaps.add(data);
        empty(data, width, i);
      } else if (!write([data], i, x)) return gathered(list, name, blank, MIXED);
    }
    return [name, width, data];
  }

  function table(value: List, blanks: Readonly<Record<string, number>> = {}) {
    const known = tables.get(value);
    if (known) return known;
    let entries: Row[];
    if (isPacked(value) && !value.rows && !(value.layout.loose && holes.has(value))) {
      entries = value.layout.fields.map(([name, width], f) => [name ?? "", width, value.held[f]]);
      if (value.layout.loose) for (const column of value.held) if (!column.desk && column.some(none)) gaps.add(column);
      if (holes.has(value)) for (const column of value.held) gaps.add(column);
    } else {
      const list = (isPacked(value) ? value.open() : value) as readonly (Readonly<Record<string, unknown>> | null)[], names = new Set(list.flatMap(item => item ? Object.keys(item) : []));
      if (!list.some(Boolean)) for (const name of Object.keys(blanks)) names.add(name);
      entries = [...names].map(name => gathered(list, name, blanks[name] ?? 0));
    }
    return tell(value, tabled(entries, value.length));
  }

  function columnOf(value: unknown, name: string, type = "any") {
    if (!isPacked(value) || value.rows) return isPacked(value) || Array.isArray(value) ? pluck(value, name, type) : null;
    const { held, layout: { bare, fields, loose }, length }: Packed = value, holed = holes.has(value), f = fields.findIndex(([known]) => known === name);
    if (bare || f < 0) return null;
    const width = fields[f][1];
    if (width > 0 || type !== "any" && typeOf(width).type !== type || loose && holed) return pluck(value, name, type);
    const data = numbersOf(held[f], width);
    let known = alone.get(data);
    if (known === undefined) alone.set(data, known = data.every(none) ? null : new Packed(Object.freeze([data]), bareOf(width), length, (loose || holed) && data.some(none)));
    return known;
  }

  function pluck(value: List, name: string, type: string) {
    const rows = isPacked(value) ? value.rows : null, column = Array.from({ length: value.length }, (_, i) => {
      const item = rows ? rows[i] : at(value, i), x: unknown = item && typeof item === "object" && !Array.isArray(item) && Object.hasOwn(item, name) ? Reflect.get(item, name) : null;
      return type === "any" || typeof x === type ? x : null;
    });
    return column.some(x => x !== null) ? gather(column) : null;
  }

  function tell(value: List, made: Table) {
    tables.set(value, made);
    values.set(made, value);
    return made;
  }

  function copied(given: ArrayLike<number>, width: number) {
    const size = sizeOf(width), data = room(given.length / size, width) as Float64Array;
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

  function numbers(given: ArrayLike<number>) {
    const data = copied(given, 0);
    if (data && !gaps.has(data)) return data.length < LONG ? Object.freeze(Array.from(data)) : new Packed([data], bareOf(0), data.length);
  }

  function packed(entries: readonly Row[], length: number, holed = false, loose = false): List {
    const fields = entries.map(([name, width]): Field => [name, width]), columns = entries.map(([, , data]) => data), far = columns.some(column => column.desk);
    if ((far || length >= LONG) && fields.length && entries.every(([, width, data]) => width !== MIXED && (holed || !gaps.has(data))))
      return new Packed(columns, layoutOf(fields, 0, loose), length, holed);
    if (far) return packed(entries.map(([name, width, data]): Row => [name, width, numbersOf(data, width)]), length, holed, loose);
    const gappy = entries.filter(([, , data]) => holed || gaps.has(data));
    const list = Array.from({ length }, (_, i) => {
      const item: Record<string, unknown> = {};
      for (const [name, width, data] of entries) {
        if (data.desk) continue;
        const at = i * sizeOf(width), x = data[at];
        if (gappy.length && (width < 0 ? x === undefined : x !== x)) continue;
        item[name] = width > 0 ? Object.freeze(Array.from(data.slice(at, at + width))) : x;
      }
      return Object.keys(item).length ? Object.freeze(item) : null;
    });
    return pack(mark(list)) ?? Object.freeze(list);
  }

  function mark<T extends readonly unknown[]>(list: T) {
    for (const item of list) {
      if (item === null) holes.add(list);
      else if (Array.isArray(item) || isPacked(item)) {
        if (holes.has(item)) holes.add(list);
        if (isPacked(item) || nests.has(item)) nests.add(list);
      }
    }
    return list;
  }

  function freezeTree<T>(value: T): T {
    if (value === null || typeof value !== "object" || Object.isFrozen(value)) return value;
    for (const child of Array.isArray(value) ? value : Object.values(value)) freezeTree(child);
    return Object.freeze(value);
  }

  function seal<T>(list: T[]): readonly T[] {
    list.forEach(freezeTree);
    return Object.freeze(mark(list));
  }
  const soles = new WeakMap<object, readonly unknown[]>();
  function sole(value: unknown) {
    if (typeof value !== "object" || value === null) return Object.freeze([value]);
    let known = soles.get(value);
    if (!known) soles.set(value, known = seal([value]));
    return known;
  }
  type Way = "flat" | "solid" | "number" | "text";
  const kept: Partial<Record<Way, number>> = { flat: 2, solid: 3 };
  const turned: Record<Way, WeakMap<object, unknown>> = { flat: new WeakMap(), solid: new WeakMap(), number: new WeakMap(), text: new WeakMap() };
  const single: Record<Way, (value: unknown) => unknown> = { flat: value => value, solid: value => value, number: value => typeof value === "boolean" ? Number(value) : value, text: value => typeof value === "number" ? String(value) : value };
  function turn(way: Way, value: unknown): unknown {
    if (!Array.isArray(value) && !isPacked(value)) return single[way](value);
    const known = turned[way].get(value), size = kept[way], made = known ?? (size ? cut(way, size, value) : turnedEach(way, value));
    if (!known) turned[way].set(value, made);
    return made;
  }
  function turnedEach(way: Way, value: List) {
    if (isPacked(value) && !value.rows && (!value.layout.bare || value.layout.widths[0] > 0)) return value;
    const list = isPacked(value) ? value.open() : value, made = list.map(item => turn(way, item));
    return made.every((item, i) => item === list[i]) ? value : gather(made);
  }
  function cut(way: Way, size: number, value: List): List {
    if (value.length === size + 1 && Array.isArray(value) && value.every(Number.isFinite)) return Object.freeze(value.slice(0, size));
    const list = isPacked(value) ? value : pack(value) ?? value;
    if (!isPacked(list)) return seal(list.map(item => turn(way, item)));
    if (list.layout !== bareOf(size + 1)) return value;
    const { columns: [from], length } = list, to = room(length, size);
    for (let i = 0; i < length; i++) for (let part = 0; part < size; part++) to[size * i + part] = from[(size + 1) * i + part];
    return new Packed([to], bareOf(size), length, holes.has(list));
  }
  const blanks = new Map<number, readonly null[]>();
  function nulls(length: number) {
    let known = blanks.get(length);
    if (!known) {
      if (blanks.size > 7) blanks.clear();
      blanks.set(length, known = seal(new Array<null>(length).fill(null)));
    }
    return known;
  }
  const gather = (list: unknown[]): List => pack(list, true) ?? (list.length >= LONG && list.every(item => item === null) ? nulls(list.length) : seal(list));
  const at = (list: unknown, i: number): unknown => (isPacked(list) ? list.at(i) : (list as readonly unknown[] | null | undefined)?.[i]) ?? null;
  const matches = (a: unknown, i: number, b: unknown, j: number, same: (a: unknown, b: unknown) => boolean) =>
    a === b && i === j || (isPacked(a) && isPacked(b) && a.layout === b.layout ? a.matches(i, b, j) : same(at(a, i), at(b, j)));

  function equal(a: unknown, b: unknown): boolean {
    if (!isPacked(a)) return isPacked(b) && equal(b, a);
    return isPacked(b) ? a.equals(b) : Array.isArray(b) && a.holds(b);
  }

  function nest(value: readonly unknown[], each: (item: unknown) => unknown) {
    const list = value.map(each);
    if (holes.has(value)) holes.add(list);
    return Object.freeze(list);
  }

  function open(value: unknown): unknown {
    return isPacked(value) ? value.open() : isNested(value) ? nest(value, open) : value;
  }

  const solids = new WeakMap<Packed, readonly unknown[]>();
  function solid(value: unknown) {
    if (!isPacked(value) || !value.rows) return value;
    let known = solids.get(value);
    if (!known) solids.set(value, known = seal(value.open()));
    return known;
  }

  function lend(value: unknown): unknown {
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

  function intact(packed: Packed, list: readonly unknown[], reader?: object) {
    const { length } = packed, all = () => packed.holds(list) && !!sure.add(list);
    if (length <= GLANCE || !reader) return all();
    let known = proven.get(list);
    if (!known) proven.set(list, known = { from: 0, readers: new WeakSet() });
    const { from, readers } = known;
    if (!readers.has(reader)) return !!readers.add(reader) && all();
    const to = Math.min(length, from + Math.max(GLANCE, Math.ceil(length / TURNS)));
    known.from = to % length;
    return packed.holds(list, from, to);
  }

  function settle(reader?: object) {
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

  function view<T>(values: Readonly<Record<string, unknown>>, give: (value: unknown, name: string) => T, names = Object.keys(values), late: (name: string) => boolean = () => false) {
    let copy: Record<string, unknown> | undefined;
    for (const name of names) {
      const value = values[name];
      if (isPacked(value) && !value.layout.bare && late(name)) {
        let given: T;
        Object.defineProperty(copy ??= { ...values }, name, { get: () => given ??= give(value, name), enumerable: true });
        continue;
      }
      const given = give(value, name);
      if (given !== value) (copy ??= { ...values })[name] = given;
    }
    return copy ? Object.freeze(copy) : values;
  }

  return {
    LONG, freezeTree, isPacked, isHoled, isNested, isMarked: (value: object) => holes.has(value) || nests.has(value), bytes, pack, again, solid, adopt, mark, seal, sole, turn, gather, grow, layoutFor, at, matches, equal, same, open, lend, settle, view, table, columnOf,
    bare: (values: Readonly<Record<string, unknown>>) => view(values, open),
    load: ({ columns, fields, cols, loose, length, holed }: Sent) => new Packed(columns, layoutOf(fields, cols, loose), length, holed),
    send: (value: Packed): Sent => ({ columns: value.held, fields: value.layout.fields, cols: value.layout.cols, loose: value.layout.loose, length: value.length, holed: holes.has(value) }),
    sizeOf: ({ held }: Packed, each: (item: unknown) => number) => held.reduce((sum, column) => sum + (column.byteLength ?? (column as unknown[]).reduce<number>((sum, item) => sum + each(item), 0)), 0),
    tell, tableOf: (value: Table) => values.get(value) ?? [],
    read: (made: Table, name: string) => numbersOf(dataOf(made.columns[name]) ?? [], made.columns[name].width).slice(),
    dataOf,
    numbersOf, tokenOf: (data: Strip) => tokens.get(data),
    far(value: Packed | Table) { return (isPacked(value) ? value : values.get(value) as Partial<Packed>).held?.filter((column): column is Far => !!column.desk) ?? []; },
    copied, numbers, isTable: (value: unknown): value is Table => values.has(value as object),
    build: (entries: readonly Row[], length: number, box?: Bounds) => tell(packed(entries, length), tabled(entries, length, box)),
  };
};
