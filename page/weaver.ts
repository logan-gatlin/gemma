import type { Kind, Table } from "../libraries/core/index.ts";
import type { Access, Copying, Walk, Weaver } from "../src/types.ts";

type Held = readonly unknown[][];
interface Part { readonly name: string; readonly f: number; readonly width: number; readonly size: number; readonly kind: string }
type Test = (x: unknown, part: Part, k: number) => boolean;
const kinds = ["number", "string", "boolean"];

function cells({ fields, cols, loose, plain, sizeOf }: Parameters<NonNullable<Weaver["cells"]>>[0]): Copying {
  const bare = fields[0][0] === null, parts = fields.map(([name, width], f): Part => ({ name: name ?? "", f, width, size: sizeOf(width), kind: width > 0 ? "number" : kinds[-width] })), [first] = parts;
  const none = loose ? (value: unknown) => value === (first.width < 0 ? null : Infinity) : (value: unknown) => value === undefined || value !== value;
  const fits: Test = (x, { kind }) => loose && x === null || (kind === "number" ? Number.isFinite(x) : typeof x === kind);
  const shown = (value: unknown, { kind }: Part) => !loose ? value : kind === "number" ? value === value ? value : null : value ?? null;
  const there = (c: Held, i: number) => !none(c[0][i * first.size]);

  function every(part: Part, x: unknown, test: Test) {
    const { width } = part;
    if (width <= 0) return test(x, part, 0);
    if (!Array.isArray(x) || x.length !== (cols ? width / cols : width)) return false;
    if (!cols) {
      for (let k = 0; k < width; k++) if (!test(x[k], part, k)) return false;
      return true;
    }
    for (let k = 0; k < width; k++) {
      const row = x[Math.floor(k / cols)];
      if (!Array.isArray(row) || row.length !== cols || !test(row[k % cols], part, k)) return false;
    }
    return true;
  }
  function all(x: unknown, test: Test) {
    if (bare) return every(first, x, test);
    if (x === null || typeof x !== "object" || !plain.has(Object.getPrototypeOf(x))) return false;
    if (Object.keys(x).length !== parts.length) return false;
    for (const part of parts) if (!every(part, (x as Table<unknown>)[part.name], test)) return false;
    return true;
  }
  function one({ width }: Part, get: (k: number) => unknown) {
    if (width <= 0) return get(0);
    if (!cols) {
      const list = new Array<unknown>(width);
      for (let k = 0; k < width; k++) list[k] = get(k);
      return list;
    }
    return Array.from({ length: width / cols }, (_, r) => Array.from({ length: cols }, (_, k) => get(r * cols + k)));
  }
  function made(get: (part: Part, k: number) => unknown) {
    if (bare) return one(first, k => get(first, k));
    const x: Record<string, unknown> = {};
    for (const part of parts) x[part.name] = one(part, k => get(part, k));
    return x;
  }

  const read = (c: Held, i: number) => there(c, i) ? made((part, k) => shown(c[part.f][i * part.size + k], part)) : null;
  const holds = (c: Held, i: number, x: unknown) => all(x, (x, part, k) => x === shown(c[part.f][i * part.size + k], part));
  const tidy = (x: unknown, none: unknown) => x === null ? none : typeof x === "number" ? x + 0 : x;
  function write(c: Held, i: number, x: unknown) {
    if (!all(x, fits)) return false;
    return all(x, (x, part, k) => {
      c[part.f][i * part.size + k] = tidy(x, part.kind === "number" ? NaN : undefined);
      return true;
    });
  }
  return {
    read, write,
    same(c: Held, i, d: Held, j) {
      for (const { f, size, kind } of parts) for (let k = 0; k < size; k++) {
        const a = c[f][i * size + k], b = d[f][j * size + k];
        if (kind === "number" ? !Object.is(a, b) : a !== b) return false;
      }
      return true;
    },
    move(c: Held, i, d: Held, j) {
      for (const { f, size } of parts) for (let k = 0; k < size; k++) c[f][i * size + k] = d[f][j * size + k];
      return there(c, i);
    },
    copy(x: unknown) {
      if (!all(x, fits)) return false;
      return made(({ name, width }, k) => {
        const own = bare ? x : (x as Table<unknown>)[name], list = own as readonly unknown[];
        return tidy(width <= 0 ? own : cols ? (list[Math.floor(k / cols)] as readonly unknown[])[k % cols] : list[k], null);
      });
    },
    open: (c: Held, length) => Array.from({ length }, (_, i) => read(c, i)),
    fill(c: Held, list, skip) {
      for (let i = 0; i < list.length; i++) if (!(list[i] === null && skip(i)) && !write(c, i, list[i])) return false;
      return true;
    },
    holds(c: Held, list, from = 0, to = list.length) {
      for (let i = from; i < to; i++) if (list[i] === null ? there(c, i) : !holds(c, i, list[i])) return false;
      return true;
    },
  };
}

function rows({ spec, walk, plain, kindOf, SHORT }: Parameters<NonNullable<Weaver["rows"]>>[0]): Access {
  type Row = { take(x: unknown, wide?: boolean): unknown } & Omit<Walk, "take">;
  const missing = (v: unknown) => v === undefined || v === null;
  const own: Omit<Row, "take"> = { clone: a => a, same: (a, b) => a === b };

  function scalar(spec: Kind): Row {
    const { literal, type: kind } = spec, fits = literal !== undefined ? (x: unknown) => x === literal : kind === "number" ? (x: unknown) => typeof x === "number" && x * 0 === 0 : (x: unknown) => typeof x === kind;
    return { ...own, take: x => !fits(x) ? undefined : typeof x === "number" ? x + 0 : x };
  }

  function record(fields: Table<Kind>): Row {
    type Item = Table<unknown>;
    const parts = Object.entries(fields).map(([key, spec]) => ({ key, free: !!spec.optional, part: part(spec.optional ?? spec) }));
    return {
      take(x, wide) {
        if (x === null || typeof x !== "object" || !plain(x)) return;
        const made: Record<string, unknown> = {};
        let count = parts.length;
        for (const { key, free, part } of parts) {
          const own = (x as Item)[key], v = free && own === undefined ? undefined : part.take(own, wide);
          if (v !== undefined) made[key] = v;
          else if (!free || own !== undefined || key in x) return;
          else count--;
        }
        return wide || count === Object.keys(x).length ? made : undefined;
      },
      clone(a: Item) {
        const made: Record<string, unknown> = {};
        for (const { key, part } of parts) if (a[key] !== undefined) made[key] = part.clone(a[key]);
        return made;
      },
      same(a: Item, b) {
        if (b === null || typeof b !== "object" || Array.isArray(b)) return false;
        let count = parts.length;
        for (const { key, free, part } of parts) if (free && a[key] === undefined) count--; else if (!part.same(a[key], (b as Item)[key])) return false;
        return count === Object.keys(b).length;
      },
    };
  }

  function list({ items = { type: "any" } as Kind, length }: Kind): Row {
    const few = length !== undefined && length <= SHORT ? length : 0, short = few === length, parts = (short ? new Array<Kind>(few).fill(items) : [items]).map(part), at = (i: number) => short ? parts[i] : parts[0];
    return {
      take(x, wide) {
        if (!Array.isArray(x) || length !== undefined && x.length !== (short ? parts.length : length)) return;
        const made = new Array<unknown>(x.length);
        for (let i = 0; i < x.length; i++) if (missing(made[i] = at(i).take(x[i], wide))) return;
        return made;
      },
      clone: (a: readonly unknown[]) => a.map((item, i) => at(i).clone(item)),
      same: (a: readonly unknown[], b) => Array.isArray(b) && a.length === b.length && a.every((item, i) => at(i).same(item, b[i])),
    };
  }

  function either(union: readonly Kind[]): Row {
    const parts = union.map(part), of = (kind: string) => parts.filter((_, i) => kindOf(union[i]) === kind);
    const [lists, records] = [of("list"), of("record")].map(parts => parts.length > 1 ? walk : parts[0] ?? walk);
    const pick = (a: unknown) => a === null || typeof a !== "object" ? own : Array.isArray(a) ? lists : records;
    return {
      take(x, wide) {
        for (const loosely of wide ? [false, true] : [false]) for (const part of parts) {
          const v = part.take(x, loosely);
          if (v !== undefined) return v;
        }
      },
      clone: a => pick(a).clone(a),
      same: (a, b) => pick(a).same(a, b),
    };
  }

  function part(spec: Kind): Row {
    if (spec.type === "any" || spec.union?.some(({ type }) => type === "any")) return walk;
    if (spec.union) return either(spec.union);
    const kind = kindOf(spec);
    return kind === "scalar" ? scalar(spec) : spec.fields ? record(spec.fields) : list(spec);
  }

  const row = part(spec), clone = (a: unknown) => a === null ? null : row.clone(a), same = (a: unknown, b: unknown) => a === null || b === null ? a === b : row.same(a, b);
  function write([rows]: Held, i: number, x: unknown, wide = false) {
    const v = row.take(x, wide);
    if (missing(v)) return false;
    rows[i] = v;
    return true;
  }
  return {
    write,
    read: ([rows]: Held, i) => clone(rows[i]),
    same: ([a]: Held, i, [b]: Held, j) => same(a[i], b[j]),
    move: ([a]: Held, i, [b]: Held, j) => (a[i] = b[j]) !== null,
    open: ([rows]: Held, length) => Array.from({ length }, (_, i) => clone(rows[i])),
    fill(c: Held, list, skip, wide) {
      for (let i = 0; i < list.length; i++) if (!(list[i] === null && skip(i)) && !write(c, i, list[i], wide)) return false;
      return true;
    },
    holds([rows]: Held, list, from = 0, to = list.length) {
      for (let i = from; i < to; i++) if (!same(rows[i], list[i])) return false;
      return true;
    },
  };
}

export const weaver = (weave: Weaver["weave"]): Weaver => ({ weave, cells, rows, all: true });
