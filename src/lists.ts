import type { Kind } from "../libraries/core/index.ts";
import type { Access, Cells, Far, Field, Layout, Near, Strip, Weaver } from "./types.ts";

type Row = readonly [name: string, width: number, data: Strip];
type Cell = readonly [x: string, place: string, kind: string];
interface Column { readonly id: number; readonly width: number }
interface Table { readonly length: number }
interface Details { readonly points: Readonly<Record<string, Kind>>; readonly columns: Readonly<Record<string, Column>>; readonly length: number }
interface Sent { readonly columns: readonly Strip[]; readonly fields: readonly Field[]; readonly cols: number; readonly loose: boolean; readonly length: number; readonly holed: boolean }

export default (weaver: Weaver) => {
  "use strict";
  const LONG = 64, WIDE = 16, SHARED = 1024, KINDS: Readonly<Record<string, number>> = { string: -1, boolean: -2 }, MIXED = -3;
  type List = Packed | readonly unknown[];
  const layouts = new Map<string, Layout>();
  const nests = new WeakSet(), views = new WeakMap<object, object>(), owners = new WeakMap<object, Packed>();
  const details = new WeakMap<Table, Details>(), short = (table: Table) => details.get(table) as Details;
  const supplied = new WeakMap<object, Table>(), tables = new WeakMap<object, Table>(), values = new WeakMap<object, List>(), columns = new WeakMap<Column, Strip>(), tokens = new WeakMap<Strip, Column>(), gaps = new WeakSet(), alone = new WeakMap<Cells, Packed | null>();

  const owned = new WeakSet<object>(), remote = new WeakSet<Pick<Far, "read">>();
  const isFar = (value: unknown): value is Far => remote.has(value as Far);
  function own<T extends object>(value: T): T {
    owned.add(value);
    return ArrayBuffer.isView(value) ? value : Object.freeze(value);
  }
  const readables = new WeakSet<object>(), source = Symbol("source");
  type Fields = Readonly<Record<string, unknown>>;
  function sourceOf(x: unknown) {
    const from = (x as { readonly [source]?: Fields } | null)?.[source];
    return from === x ? undefined : from;
  }
  function dictionary<T = unknown>(source?: object | null): Record<string, T> {
    const result = Object.create(null);
    return source ? Object.assign(result, source) : result;
  }

  function isRecord(x: object) {
    const prototype: unknown = Object.getPrototypeOf(x);
    return (prototype === Object.prototype || prototype === null) && !(source in x);
  }
  const extras = new WeakMap<object, Fields>();
  const extraOf = (value: unknown) => extras.get(value as object);
  function include<T extends object>(value: T, fields?: Fields) {
    if (!fields) return value;
    extras.set(value, fields);
    for (const [name, item] of Object.entries(fields)) {
      if (Array.isArray(value) && (name in value || /^(0|[1-9][0-9]*)$/.test(name))) continue;
      Object.defineProperty(value, name, { enumerable: true, value: item });
    }
    return value;
  }
  function named(value: List, fields?: Fields): List {
    if (fields === extraOf(value)) return value;
    if (!isPacked(value)) return seal(include(value.slice(), fields));
    const made = new Packed(value.held, value.layout, value.length, value.holed);
    if (fields) extras.set(made, fields);
    return made;
  }
  function readable<T extends object>(value: T, parts: Readonly<Record<string, () => unknown>>, enumerable = true, fields?: Fields): T {
    const record = dictionary(value) as T;
    include(record, fields);
    for (const [name, get] of Object.entries(parts)) Object.defineProperty(record, name, { get, enumerable });
    if (!enumerable) Object.assign(record, { [source]: record });
    readables.add(record);
    return own(record);
  }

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
  function same(a: Strip, b: Strip) {
    if (a === b) return true;
    if (isFar(a) || isFar(b) || a.length !== b.length || apart(a, b)) return false;
    if (!Array.isArray(a)) return !Array.isArray(b) && Buffer.compare(bytes(a), bytes(b)) === 0;
    if (!Array.isArray(b)) return false;
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
    return true;
  }

  const opened = new WeakMap<Strip, Near>();
  function numbersOf(data: Strip, width: number) {
    if (!isFar(data)) return data;
    let numbers = opened.get(data);
    if (!numbers) {
      const given = data.read();
      numbers = room(given.length / sizeOf(width), width);
      for (let i = 0; i < given.length; i++) numbers[i] = given[i] * 0 === 0 ? given[i] + 0 : 0;
      opened.set(data, numbers);
    }
    return numbers;
  }

  function compile(fields: readonly Field[], cols: number, loose: boolean): Access {
    const bare = fields[0][0] === null, tests = new Set<string>(), cells: Cell[] = [];
    function row(x: string, n: number, part: (x: string, i: number) => string) {
      tests.add(`Array.isArray(${x}) && ${x}.length === ${n}`);
      return `[${Array.from({ length: n }, (_, k) => part(`${x}[${k}]`, k))}]`;
    }
    function whole(cell: (...about: Cell) => string) {
      const parts = fields.map(([name, width], f) => {
        const x = bare ? "x" : `x[${JSON.stringify(name)}]`, at = (k: number) => `c${f}[i * ${width} + ${k}]`;
        if (!bare) tests.add(`Object.hasOwn(x, ${JSON.stringify(name)})`);
        if (width <= 0) return cell(x, `c${f}[i]`, ["number", "string", "boolean"][-width]);
        return cols ? row(x, width / cols, (x, r) => row(x, cols, (x, k) => cell(x, at(r * cols + k), "number"))) : row(x, width, (x, k) => cell(x, at(k), "number"));
      });
      return bare ? parts[0] : fields.map(([name], f) => `row[${JSON.stringify(name)}] = ${parts[f]};`).join(" ");
    }
    const clean = (x: string, kind: string, empty: string) => ((value: string) => loose ? `(${x} === null ? ${empty} : ${value})` : value)(kind === "number" ? x + " + 0" : x);
    const out = (place: string, kind: string) => !loose ? place : kind === "number" ? `(${place} === ${place} ? ${place} : null)` : `(${place} ?? null)`;
    const read = whole((x, place, kind) => (cells.push([x, place, kind]), out(place, kind)));
    const check = (test: (cell: Cell) => string) => (bare ? "" : `if (x === null || typeof x !== "object" || !isRecord(x)) return false;
      let n = 0; for (const name in x) n++; if (n !== ${fields.length}) return false;`) + `if (!(${[...tests, ...cells.map(test)].join(" && ")})) return false;`;
    const fits = check(([x, , kind]) => `(${loose ? `${x} === null || ` : ""}${kind === "number" ? `Number.isFinite(${x})` : `typeof ${x} === "${kind}"`})`);
    const first = `c0[i * ${sizeOf(fields[0][1])}]`, text = fields[0][1] < 0;
    const there = loose ? `${first} !== ${text ? null : Infinity}` : text ? `${first} !== undefined` : `${first} === ${first}`;
    const store = `${fits} ${cells.map(([x, place, kind]) => `${place} = ${clean(x, kind, kind === "number" ? "NaN" : "undefined")};`).join(" ")}`, equal = check(([x, place, kind]) => `${x} === ${out(place, kind)}`);
    const theirs = (place: string) => place.replace("c", "d").replace("[i", "[j");
    const same = ([, place, kind]: Cell) => kind === "number" ? `Object.is(${place}, ${theirs(place)})` : `${place} === ${theirs(place)}`;
    const own = (name: string) => `const ${fields.map((_, f) => `${name}${f} = ${name}[${f}]`)};`;
    const load = (target: string) => bare ? `${target} ${read};` : `const row = dictionary(); ${read} ${target} row;`;
    const make = weaver.weave<(known: typeof isRecord, create: typeof dictionary) => Access>(["isRecord", "dictionary"], `return {
      read(c, i) { ${own("c")} if (!(${there})) return null; ${load("return")} },
      same(c, i, d, j) { ${own("c")} ${own("d")} return ${cells.map(same).join(" && ")}; },
      move(c, i, d, j) { ${own("c")} ${own("d")} ${cells.map(([, place]) => `${place} = ${theirs(place)};`).join(" ")} return ${there}; },
      write(c, i, x) { ${own("c")} ${store} return true; },
      open(c, length) { ${own("c")} const list = new Array(length); for (let i = 0; i < length; i++) { if (!(${there})) list[i] = null; else { ${load("list[i] =")} } } return list; },
      fill(c, list, skip) { ${own("c")} for (let i = 0; i < list.length; i++) { const x = list[i]; if (x === null && skip(i)) continue; ${store} } return true; },
      holds(c, list, from = 0, to = list.length) { ${own("c")} for (let i = from; i < to; i++) { const x = list[i]; if (x === null) { if (${there}) return false; continue; } ${equal} } return true; },
    }`);
    return (make ? make(isRecord, dictionary) : weaver.cells?.({ fields, cols, loose, isRecord, sizeOf, dictionary })) as Access;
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
  const bares = new Map<number, Layout>();
  function bareOf(width: number, cols = 0) {
    const key = width * (WIDE + 1) + cols;
    let known = bares.get(key);
    if (!known) bares.set(key, known = layoutOf([[null, width]], cols));
    return known;
  }

  const widthOf = (x: unknown) => typeof x === "number" ? 0 : Array.isArray(x) ? x.length && x.length <= WIDE ? x.length : MIXED : KINDS[typeof x] ?? MIXED;

  const packs = (fields: readonly Field[]) => fields.length && fields.every(([, width]) => width !== MIXED);

  function layoutFor(item: unknown): Layout | undefined {
    if (item === null || typeof item !== "object") return widthOf(item) === MIXED ? undefined : bareOf(widthOf(item));
    if (readables.has(item)) return;
    if (Array.isArray(item)) {
      const rows = item.length, deep = Array.isArray(item[0]), cols = deep ? item[0].length : 0;
      return rows && rows <= WIDE && cols <= WIDE && (!deep || cols) ? bareOf(rows * (cols || 1), cols) : undefined;
    }
    if (!isRecord(item)) return;
    const fields = Object.entries(item).map(([name, part]): Field => [name, widthOf(part)]);
    return packs(fields) ? layoutOf(fields) : undefined;
  }

  function looseFor(list: readonly unknown[], item: unknown) {
    if (item === null || typeof item !== "object" || Array.isArray(item) || readables.has(item)) return;
    const rows = list as readonly (Record<string, unknown> | null)[];
    const fields = Object.keys(item).map((name): Field => [name, widthOf(rows.find(item => item && Object.hasOwn(item, name) && item[name] != null)?.[name] ?? "")]);
    return packs(fields) && fields.every(([, width]) => width <= 0) ? layoutOf(fields, 0, true) : undefined;
  }

  class Packed {
    readonly held: readonly Strip[];
    readonly layout: Layout;
    readonly length: number;
    readonly far: boolean;
    readonly holed: boolean;
    #columns?: readonly Near[];
    constructor(held: readonly Strip[], layout: Layout, length: number, holed = false) {
      this.held = held;
      this.layout = layout;
      this.length = length;
      this.far = held.some(isFar);
      if (!this.far) this.#columns = held as readonly Near[];
      this.holed = holed;
      Object.freeze(this);
    }
    get columns() {
      return this.#columns ??= this.held.map((column, f) => numbersOf(column, this.layout.widths[f]));
    }
    at(i: number) {
      return freezeTree(this.layout.read(this.columns, i));
    }
    kinds(): (readonly [i: number, item: unknown])[] {
      if (this.far) return [[0, this.layout.read(this.held.map((column, f) => isFar(column) ? new Float64Array(sizeOf(this.layout.widths[f])) : column), 0)]];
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
      return f < 0 || this.layout.loose && this.holed ? null : numbersOf(this.held[f], 0);
    }
    open() {
      return include(this.layout.open(this.columns, this.length), extraOf(this));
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
  const isNested = (value: unknown): value is readonly unknown[] | Fields => value !== null && typeof value === "object" && nests.has(value);

  function pack(list: readonly unknown[], more: (list: readonly unknown[]) => Iterable<Layout | null> = () => []) {
    const { length } = list;
    if (length < LONG) return;
    const owner = owners.get(list);
    if (owner) return owner;
    const first = list[0] ?? list.find(item => item !== null);
    function filled(layout?: Layout | null) {
      if (!layout) return;
      const { columns, skip, done } = grow(layout, length);
      return layout.fill(columns, list, skip) ? done() : undefined;
    }
    let made = filled(layoutFor(first)) ?? filled(looseFor(list, first));
    if (!made && first != null) for (const layout of more(list)) made ??= filled(layout);
    return made && named(made, extraOf(list));
  }

  function again(value: Packed, layout: Layout) {
    const { columns, skip, done } = grow(layout, value.length), list = value.rows ?? value.open();
    if (layout.fill(columns, list, skip)) return !value.rows && layout.holds(columns, list) ? value : named(done(), extraOf(value));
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

  function readings(value: unknown) {
    if (value === null) return () => null;
    if (isPacked(value)) {
      const { layout } = value;
      if (layout.rows || layout.widths.includes(-1)) return;
      const { columns } = value;
      if (layout === bareOf(0)) {
        const data = columns[0] as Float64Array;
        if (value.holed) return (i: number) => {
          const x = data[i];
          return x === x ? x : null;
        };
        return (i: number) => data[i];
      }
      return (i: number) => layout.read(columns, i);
    }
    const scalar = (x: unknown) => x === null || typeof x === "boolean" || Number.isFinite(x);
    if (Array.isArray(value) && value.every(row => row === null || Array.isArray(row) && row.length <= WIDE && row.every(scalar))) return (i: number) => value[i];
  }

  function writer(kind: Kind, count: number, nested: boolean) {
    if (nested || kind.type === "array") {
      const type = nested ? kind.type : kind.items?.type;
      if (type !== "number" && type !== "boolean") return;
      const fits = type === "number" ? Number.isFinite : (n: unknown) => typeof n === "boolean";
      const made = new Array<unknown>(count);
      const put = (i: number, row: unknown) => {
        if (row !== null && (!Array.isArray(row) || row.length > WIDE || !nested && kind.length !== undefined && kind.length !== row.length || !row.every(n => n === null || fits(n)))) return false;
        made[i] = row;
        return true;
      };
      return { put, done: () => gather(made) };
    }
    const width = ({ type, length, items }: Kind) => type === "number" ? 0 : type === "boolean" ? -2 :
      (type === "vector" || type === "color") && items?.type === "number" && length && length <= WIDE ? length : MIXED;
    const fields = kind.fields && Object.entries(kind.fields).map(([key, part]): Field => [key, width(part)]);
    const layout = fields ? packs(fields) && layoutOf(fields) : width(kind) !== MIXED && bareOf(width(kind));
    if (!layout) return;
    const { columns, skip, done } = grow(layout, count);
    if (kind.type === "boolean") {
      const column = columns[0] as unknown[];
      const put = (i: number, value: unknown) => {
        if (value === null) return skip(i);
        if (typeof value !== "boolean") return false;
        column[i] = value;
        return true;
      };
      return { put, done };
    }
    return { put: (i: number, value: unknown) => value === null ? skip(i) : layout.write(columns, i, value), done };
  }

  function adopt(list: unknown, prior: unknown) {
    if (!isPacked(list) || !isPacked(prior) || extraOf(list) || extraOf(prior) || list.layout !== prior.layout || list.length !== prior.length) return list;
    if (list.rows) return list.equals(prior) ? prior : list;
    const columns = list.held.map((column, c) => same(column, prior.held[c]) ? prior.held[c] : column);
    if (columns.every((column, c) => column === prior.held[c])) return prior;
    return columns.every((column, c) => column === list.held[c]) ? list : new Packed(columns, list.layout, list.length, list.holed);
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
  const marked = (data: Strip, width: number) => (token(data, width), data);
  const typeOf = (width: number) => width > 0 ? Object.freeze({ type: "vector", items: kinds[0], length: width }) as Kind : kinds[-width];

  function tabled(entries: readonly Row[], length: number, fields?: Fields): Table {
    const points = dictionary<Kind>(), held = dictionary<Column>(), parts = dictionary<() => unknown>();
    for (const [name, width, data] of entries) {
      points[name] = typeOf(width);
      held[name] = token(data, width);
      if (name && name !== "length") {
        const words = Array.isArray(data) && own(data.map(x => x ?? null));
        parts[name] = () => words || own(numbersOf(data, width));
      }
    }
    const table = readable({ length }, parts, true, fields);
    details.set(table, { points: Object.freeze(points), columns: Object.freeze(held), length });
    return table;
  }

  function namedTable(table: Table, fields?: Fields) {
    const { columns, length } = short(table);
    const entries = Object.entries(columns).map(([name, column]): Row => [name, column.width, dataOf(column)!]);
    return tell(named(values.get(table)!, fields), tabled(entries, length, fields));
  }

  function widthIn(list: readonly (Readonly<Record<string, unknown>> | null)[], name: string, blank: number) {
    const [width = blank, ...more] = new Set(list.filter(item => item && Object.hasOwn(item, name) && item[name] !== undefined).map(item => widthOf(item?.[name])));
    return more.length ? MIXED : width;
  }

  function gathered(list: readonly (Readonly<Record<string, unknown>> | null)[], name: string, blank: number, width = widthIn(list, name, blank)): Row {
    const data = room(list.length, width), write = width === MIXED ? ([data]: readonly Cells[], i: number, x: unknown) => { data[i] = x as number; return true; } : bareOf(width).write;
    for (let i = 0; i < list.length; i++) {
      const item = list[i], x = item && Object.hasOwn(item, name) ? item[name] : undefined;
      if (x === undefined) {
        gaps.add(data);
        empty(data, width, i);
      } else if (!write([data], i, x)) return gathered(list, name, blank, MIXED);
    }
    return [name, width, data];
  }

  function table(value: List, blanks: Readonly<Record<string, number>> = {}) {
    const known = supplied.get(value) ?? tables.get(value);
    if (known) return known;
    let entries: Row[];
    if (isPacked(value) && !value.rows && !(value.layout.loose && value.holed)) {
      entries = value.layout.fields.map(([name, width], f) => [name ?? "", width, value.held[f]]);
      if (value.layout.loose) for (const column of value.held) if (!isFar(column) && column.some(none)) gaps.add(column);
      if (value.holed) for (const column of value.held) gaps.add(column);
    } else {
      const list = (isPacked(value) ? value.open() : value) as readonly (Readonly<Record<string, unknown>> | null)[], names = new Set(list.flatMap(item => item && !readables.has(item) ? Object.keys(item) : []));
      if (!list.some(Boolean)) {
        const made = tabled(Object.entries(blanks).map(([name, width]) => gathered(list, name, width)), list.length, extraOf(value));
        values.set(made, value);
        return made;
      }
      entries = [...names].map(name => gathered(list, name, Object.hasOwn(blanks, name) ? blanks[name] : 0));
    }
    return tell(value, tabled(entries, value.length, extraOf(value)), tables);
  }

  function columnOf(value: unknown, name: string, type = "any") {
    if (!isPacked(value) || value.rows) return isPacked(value) || Array.isArray(value) ? pluck(value, name, type) : null;
    const { held, layout: { bare, fields, loose }, length, holed }: Packed = value, f = fields.findIndex(([known]) => known === name);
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

  function raw(value: unknown, name: string | null = null) {
    if (!isPacked(value) || value.rows || value.holed) return null;
    const { held, layout: { fields, cols, loose } }: Packed = value, f = cols || loose ? -1 : fields.findIndex(([known, width]) => known === name && width >= 0);
    return f < 0 ? null : { data: held[f] as Float64Array | Far, width: fields[f][1] };
  }

  function series(value: unknown) {
    if (typeof value === "number") return value;
    if (isPacked(value) && value.length >= SHARED && value.layout === bareOf(0)) return value.columns[0] as Float64Array;
  }

  function mask(value: unknown) {
    return isPacked(value) && value.layout === bareOf(-2) ? value.columns[0] : null;
  }

  function selected(list: Packed, rows: readonly number[] | Uint32Array, holed: boolean) {
    const { layout } = list, count = rows.length;
    let order: Float32Array<ArrayBuffer> | undefined;
    const columns = list.held.map((from, f) => {
      const width = layout.widths[f], size = sizeOf(width);
      if (isFar(from)) return marked(from.few(order ??= new Float32Array(rows), size), width);
      const to = room(count, width);
      if (size === 1) for (let i = 0; i < count; i++) to[i] = from[rows[i]];
      else for (let i = 0, j = 0; i < count; i++) {
        const at = rows[i] * size;
        for (let k = 0; k < size; k++) to[j++] = from[at + k];
      }
      return to;
    });
    return new Packed(columns, layout, count, holed);
  }

  function indexed(value: unknown) {
    if (!isPacked(value) || value.length < SHARED) return null;
    const { layout, held, length, holed, far } = value;
    if (layout.rows || layout.loose || layout.widths.some(width => width < 0) || far && held.some(data => data.length > 65535 * 256)) return null;
    return {
      length, gaps: holed ? { data: value.columns[0], width: sizeOf(layout.widths[0]) } : undefined,
      take(rows: Uint32Array) {
        if (!rows.length) return own([]);
        const result = selected(value, rows, holed && rows.length === length);
        return rows.length < LONG ? seal(result.open()) : result;
      },
    };
  }

  function thin(value: List, rows: readonly number[]): List {
    if (isPacked(value) && (value.far || rows.length >= LONG && !value.layout.rows && !value.layout.loose && !value.holed))
      return selected(value, rows, value.holed);
    return gather(rows.map(i => at(value, i)));
  }
  const swapped = (value: Packed, held: readonly Strip[]) => named(new Packed(held.map((column, f) => marked(column, value.layout.widths[f])), value.layout, value.length, value.holed), extraOf(value));

  function tell(value: List, made: Table, cache = supplied) {
    cache.set(value, made);
    values.set(made, value);
    return made;
  }

  function copied(given: ArrayLike<number>, width: number) {
    const size = sizeOf(width), data = room(given.length / size, width) as Float64Array;
    let off = 0;
    for (let i = 0; i < given.length; i++) {
      const x = given[i] ?? NaN;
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

  const isTyped = (value: unknown): value is NodeJS.TypedArray => ArrayBuffer.isView(value) && !(value instanceof DataView);
  const isColumn = (value: unknown): value is Float64Array => isTyped(value) && !(value instanceof BigInt64Array || value instanceof BigUint64Array);
  function columnFrom(given: unknown, length: number, blank: number): readonly [width: number, data: Strip | undefined] | undefined {
    const own = dataOf(given) ?? (tokens.has(given as Strip) || isFar(given) ? given as Strip : undefined), plain = Array.isArray(given), list = given as ArrayLike<number>;
    if (own) {
      const wide = tokens.get(own)?.width ?? (length ? own.length / length : blank);
      return own.length === length * sizeOf(wide) ? [wide === 1 ? 0 : wide, own] : undefined;
    }
    if (!plain && !isColumn(given)) return;
    const kinds = new Set<number>();
    const data: unknown[] | null = plain ? Array.from(given, item => {
      if (item !== null) kinds.add(widthOf(item));
      return item ?? undefined;
    }) : null;
    const [kind = plain ? Math.min(0, blank) : 0, ...more] = kinds, width = kind || (length ? list.length / length : Math.max(1, blank));
    if (more.length || kind > 0 || kind === MIXED || width === 0 || !Number.isInteger(width) || list.length !== length * sizeOf(width)) return;
    if (width > 0 || !data) return [width > 1 ? width : 0, copied(data as number[] ?? list, width)];
    if (data.includes(undefined)) gaps.add(data);
    return [width, data];
  }

  function packed(entries: readonly Row[], length: number, holed = false, loose = false): List {
    const fields = entries.map(([name, width]): Field => [name, width]), columns = entries.map(([, , data]) => data), far = columns.some(isFar);
    if ((far || length >= LONG) && fields.length && entries.every(([, width, data]) => width !== MIXED && (holed || !gaps.has(data))))
      return new Packed(columns, layoutOf(fields, 0, loose), length, holed);
    if (far) return packed(entries.map(([name, width, data]): Row => [name, width, numbersOf(data, width)]), length, holed, loose);
    const gappy = entries.filter(([, , data]) => holed || gaps.has(data));
    const list = Array.from({ length }, (_, i) => {
      const item = dictionary();
      for (const [name, width, data] of entries) {
        if (isFar(data)) continue;
        const at = i * sizeOf(width), x = data[at];
        if (gappy.length && (width < 0 ? x === undefined : x !== x)) continue;
        item[name] = width > 0 ? own(Array.from(data.slice(at, at + width))) : x;
      }
      return Object.keys(item).length ? own(item) : null;
    });
    return pack(list) ?? own(list);
  }

  function mark<T extends readonly unknown[]>(list: T) {
    if (list.some(item => isPacked(item) || isNested(item))) nests.add(list);
    return list;
  }

  function freezeTree<T>(value: T): T {
    if (value === null || typeof value !== "object" || Object.isFrozen(value) || isTyped(value)) return value;
    for (const child of Array.isArray(value) ? value : Object.values(value)) freezeTree(child);
    return own(value);
  }

  function seal<T>(list: T[]): readonly T[] {
    list.forEach(freezeTree);
    return own(mark(list));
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
  function turn(way: Way | { readonly vector: number }, value: unknown): unknown {
    if (typeof way === "object") {
      if (!Array.isArray(value) && !isPacked(value)) return value;
      const list = isPacked(value) ? value.open() : value, width = way.vector;
      if (list.length === width) return sole(list);
      if (list.length % width) return value;
      return seal(Array.from({ length: list.length / width }, (_, i) => list.slice(i * width, (i + 1) * width)));
    }
    if (!Array.isArray(value) && !isPacked(value)) return single[way](value);
    const known = turned[way].get(value), size = kept[way], made = known ?? (size ? cut(way, size, value) : turnedEach(way, value));
    if (!known) turned[way].set(value, made);
    return made;
  }
  function turnedEach(way: Way, value: List) {
    if (!kept[way] && isPacked(value) && !value.rows && (!value.layout.bare || value.layout.widths[0] > 0)) return value;
    const list = isPacked(value) ? value.open() : value, made = list.map(item => turn(way, item));
    return made.every((item, i) => item === list[i]) ? value : named(gather(made), extraOf(value));
  }
  function asVector(value: unknown) {
    if ((!Array.isArray(value) && !isPacked(value)) || value.length < 2 || value.length > 4) return;
    const parts = isPacked(value) ? value.open() : value;
    if (parts.every(Number.isFinite)) return parts;
  }
  function cut(way: Way, size: number, value: List): List {
    const parts = value.length === size + 1 && asVector(value);
    if (parts) return Object.freeze(parts.slice(0, size));
    const list = isPacked(value) ? value : pack(value) ?? value;
    if (!isPacked(list) || list.layout !== bareOf(size + 1)) return turnedEach(way, value);
    const { columns: [from], length } = list, to = room(length, size);
    for (let i = 0; i < length; i++) for (let part = 0; part < size; part++) to[size * i + part] = from[(size + 1) * i + part];
    return new Packed([to], bareOf(size), length, list.holed);
  }
  function opaque(list: Packed, sample: unknown) {
    const { layout, length, holed } = list;
    if (layout.cols || layout.loose || !sample || typeof sample !== "object") return;
    const held = list.held.slice(), fields = layout.fields.map(([name, width], f): Field => {
      const part = name === null ? sample : Reflect.get(sample, name);
      if (width !== 3 || !Array.isArray(part) || part.length !== 4) return [name, width];
      const from = numbersOf(held[f], 3), to = room(length, 4);
      for (let i = 0, j = 0; i < length * 3; i += 3, j += 4) {
        to[j] = from[i], to[j + 1] = from[i + 1], to[j + 2] = from[i + 2], to[j + 3] = none(from[i]) ? NaN : 1;
      }
      held[f] = to;
      return [name, 4];
    });
    if (held.some((column, f) => column !== list.held[f])) return named(new Packed(held, layoutOf(fields), length, holed), extraOf(list));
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
  const gather = (list: unknown[]): List => pack(list) ?? (list.length >= LONG && list.every(item => item === null) ? nulls(list.length) : seal(list));
  const at = (list: unknown, i: number): unknown => (isPacked(list) ? list.at(i) : (list as readonly unknown[] | null | undefined)?.[i]) ?? null;
  const matches = (a: unknown, i: number, b: unknown, j: number, same: (a: unknown, b: unknown) => boolean) =>
    a === b && i === j || (isPacked(a) && isPacked(b) && a.layout === b.layout ? a.matches(i, b, j) : same(at(a, i), at(b, j)));

  const isTable = (value: unknown): value is Table => values.has(value as object);
  function expand(column: unknown): unknown {
    if (!Array.isArray(column) && !isPacked(column)) return column;
    if (column.length === 1) {
      const value = at(column, 0);
      if (value === null) return nulls(1);
      if (isPacked(value) || Array.isArray(value)) return value;
      if (isTable(value)) return values.get(value);
    }
    const flat: unknown[] = [];
    for (let i = 0; i < column.length; i++) {
      const item = at(column, i);
      const row = isTable(item) ? values.get(item) : item;
      if (isPacked(row) || Array.isArray(row) || isColumn(row)) {
        for (let j = 0; j < row.length; j++) flat.push(at(row, j));
      } else flat.push(row);
    }
    return gather(flat);
  }

  function equal(a: unknown, b: unknown): boolean {
    if (!isPacked(a)) return isPacked(b) && equal(b, a);
    return isPacked(b) ? a.equals(b) : Array.isArray(b) && a.holds(b);
  }

  function open(value: unknown): unknown {
    if (!isPacked(value) && !isNested(value)) return value;
    let list = views.get(value);
    if (!list) {
      if (isPacked(value)) list = seal(value.open());
      else if (Array.isArray(value)) list = seal(value.map(open));
      else {
        const row = dictionary();
        for (const [key, item] of Object.entries(value)) {
          if (isPacked(item) || isNested(item)) Object.defineProperty(row, key, { enumerable: true, get: () => open(item) });
          else row[key] = item;
        }
        list = own(row);
      }
      views.set(value, list);
      if (isPacked(value)) owners.set(list, value);
    }
    return list;
  }

  const solid = (value: unknown) => isPacked(value) && value.rows ? open(value) : value;

  function view<T>(values: Readonly<Record<string, unknown>>, give: (value: unknown, name: string) => T) {
    let copy: Record<string, unknown> | undefined;
    for (const name of Object.keys(values)) {
      const value = values[name], given = give(value, name);
      if (given !== value) (copy ??= dictionary(values))[name] = given;
    }
    return copy ? Object.freeze(copy) : values;
  }

  return {
    nested(record: object) { nests.add(record); },
    LONG, dictionary, freezeTree, readable, source, sourceOf, owned, own, isFar, register(column: Pick<Far, "read">) { remote.add(column); return column; }, extraOf, named, namedTable, isRecord, isPacked, isNested, bytes, pack, again, solid, adopt, mark, seal, sole, turn, opaque, gather, grow, at, matches, equal, same, open, view, table, columnOf, raw, nulls, thin, swapped,
    series, mask, indexed, asVector, SHARED, WIDE, readings, writer,
    scalarColumn(values: Float64Array | unknown[], type?: string) {
      if (values.length < SHARED) return;
      if (Array.isArray(values)) {
        if (type === "number") {
          for (let i = 0; i < values.length; i++) if (!Number.isFinite(values[i])) return;
          const data = copied(values as number[], 0);
          return data && new Packed([data], bareOf(0), values.length);
        }
        if (type !== "boolean") return;
        const packed = pack(values);
        return isPacked(packed) && packed.layout === bareOf(-2) ? packed : undefined;
      }
      if (type !== "number") return;
      const data = copied(values, 0);
      if (data && !gaps.has(data)) return new Packed([data], bareOf(0), values.length);
    },
    indices(rows: Uint32Array) {
      const data = room(rows.length, 0) as Float64Array;
      data.set(rows);
      return new Packed([data], bareOf(0), rows.length);
    },
    plain(data: Far | Float64Array, count: number) {
      const width = data.length === count ? 0 : data.length / count;
      return new Packed([marked(data, width)], bareOf(width), count);
    },
    bare: (values: Readonly<Record<string, unknown>>) => view(values, open),
    load: ({ columns, fields, cols, loose, length, holed }: Sent) => new Packed(columns, layoutOf(fields, cols, loose), length, holed),
    send: (value: Packed): Sent => ({ columns: value.held, fields: value.layout.fields, cols: value.layout.cols, loose: value.layout.loose, length: value.length, holed: value.holed }),
    sizeOf: ({ held }: Packed, each: (item: unknown) => number) => held.reduce((sum, column) => sum + (column.byteLength ?? (column as unknown[]).reduce<number>((sum, item) => sum + each(item), 0)), 0),
    tell, supplied: (value: object) => supplied.get(value), tableOf: (value: Table) => values.get(value) ?? [],
    short,
    expand, isTyped, isColumn, columnFrom, typeOf, dataOf,
    numbersOf, tokenOf: (data: Strip) => tokens.get(data),
    far(value: Packed | Table) { return (isPacked(value) ? value : values.get(value) as Partial<Packed>).held?.filter(isFar) ?? []; },
    stored: (list: unknown) => owners.get(list as object), isTable,
    build: (entries: readonly Row[], length: number, fields?: Fields) => tell(named(packed(entries, length), fields), tabled(entries, length, fields)),
  };
};
