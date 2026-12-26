import type { Kind, Shape, Side, Table } from "../libraries/core/index.ts";
import type { Access, Layout, Walk, Weaver } from "./types.ts";

interface Text { take(x: string): string; clone(a: string): string; same(a: string, b: string): string }
interface Part { readonly key: string; readonly free: boolean; readonly part: Text }

export default (api: { readonly weaver: Weaver; whole(value: unknown): boolean; isMarked(value: object): boolean }) => {
  "use strict";
  const { whole, isMarked, weaver } = api;
  const SHORT = 16, SAMPLES = 32, MOST = 4096, DEEP = 4, WIDE = 64, scalars: readonly unknown[] = ["number", "string", "boolean"], layouts = new WeakMap<object, Layout | null>();
  const plain = (x: object) => {
    const prototype = Object.getPrototypeOf(x);
    return prototype === Object.prototype || prototype === null;
  };
  let left = 0;

  function copied(x: unknown): unknown {
    if (x === null || typeof x === "string" || typeof x === "boolean") return x;
    if (typeof x === "number") return x * 0 === 0 ? x + 0 : undefined;
    if (typeof x !== "object" || --left < 0) return;
    const still = Object.isFrozen(x);
    if (still && whole(x)) return;
    if (Array.isArray(x)) {
      const list = new Array<unknown>(x.length);
      for (let i = 0; i < x.length; i++) {
        const item = copied(x[i]);
        if (item === undefined || (item === null ? isMarked(x) : still && typeof item === "object" && !Array.isArray(item))) return;
        list[i] = item;
      }
      return list;
    }
    if (!plain(x)) return;
    const copy: Record<string, unknown> = {}, from = x as Readonly<Record<string, unknown>>;
    for (const name in from) {
      const item = copied(from[name]);
      if (item === undefined || name === "__proto__") return;
      copy[name] = item;
    }
    return copy;
  }

  const walk: Walk = {
    take(x) {
      left = MOST;
      return copied(x);
    },
    clone(a) {
      if (a === null || typeof a !== "object") return a;
      if (Array.isArray(a)) {
        const list = new Array<unknown>(a.length);
        for (let i = 0; i < a.length; i++) list[i] = walk.clone(a[i]);
        return list;
      }
      const copy: Record<string, unknown> = {}, from = a as Readonly<Record<string, unknown>>;
      for (const name in from) copy[name] = walk.clone(from[name]);
      return copy;
    },
    same(a, b) {
      if (a === b) return true;
      if (a === null || b === null || typeof a !== "object" || typeof b !== "object" || Array.isArray(a) !== Array.isArray(b)) return false;
      if (Array.isArray(a) && Array.isArray(b)) {
        if (a.length !== b.length) return false;
        for (let i = 0; i < a.length; i++) if (!walk.same(a[i], b[i])) return false;
        return true;
      }
      const [one, other] = [a, b] as Readonly<Record<string, unknown>>[];
      let n = Object.keys(b).length;
      for (const name in one) if (n-- === 0 || !walk.same(one[name], other[name])) return false;
      return n === 0;
    },
  };

  const isAny = (spec: Kind) => spec === "any";
  const short = (length?: Side) => typeof length === "number" && length <= SHORT;
  const kindOf = (spec: Kind) => scalars.includes(spec) || Object.hasOwn(spec, "literal") ? "scalar" : spec.fields ? "record" : spec.tuple || spec.items ? "list" : null;
  const flat = (spec: Kind) => kindOf(spec) === "scalar" || (spec.tuple ?? (short(spec.length) ? [spec.items] : [null])).every(part => part && kindOf(part) === "scalar");

  function compile(spec: Kind): Access | null {
    const code: string[] = [], walker: Text = { take: x => `walk.take(${x})`, clone: a => `walk.clone(${a})`, same: (a, b) => `walk.same(${a}, ${b})` };
    let count = 0;
    function define(take: string, clone: string, same: string): Text {
      const id = count++;
      code.push(`function take${id}(x, wide) { ${take} }`, `function clone${id}(a) { ${clone} }`, `function same${id}(a, b) { ${same} }`);
      return { take: x => `take${id}(${x}, wide)`, clone: a => `clone${id}(${a})`, same: (a, b) => `same${id}(${a}, ${b})` };
    }
    const all = <T>(list: readonly T[], text: (item: T, i: number) => string, between = " ") => list.map(text).join(between);

    function scalar(spec: Kind): Text {
      const text = spec.literal === undefined ? null : JSON.stringify(spec.literal);
      const test = (x: string) => text ? `${x} === ${text}` : `typeof ${x} === "${spec}"` + (spec === "number" ? ` && ${x} * 0 === 0` : "");
      return { take: x => `(${test(x)} ? ${text ?? (spec === "number" ? x + " + 0" : x)} : undefined)`, clone: a => a, same: (a, b) => `${a} === ${b}` };
    }

    function record(fields: Table<Kind>): Text | null {
      if (Object.hasOwn(fields, "__proto__")) return null;
      const parts: Part[] = [];
      for (const [name, spec] of Object.entries(fields)) {
        const made = part(spec.optional ?? spec);
        if (!made) return null;
        parts.push({ key: JSON.stringify(name), free: !!spec.optional, part: made });
      }
      const lead = parts.findIndex(({ free }) => free), first = lead < 0 ? parts : parts.slice(0, lead), rest = parts.slice(first.length), free = parts.filter(({ free }) => free);
      const build = (cell: (part: Part, bare?: boolean) => string) => `const made = { ${all(first, part => `${part.key}: ${cell(part)}`, ", ")} };
        ${all(rest, part => `${part.free ? `if (${cell(part, true)} !== undefined) ` : ""}made[${part.key}] = ${cell(part)};`)} return made;`;
      return define(`if (x === null || typeof x !== "object" || !plain(x)) return;
        ${all(parts, ({ key, free, part }, i) => `const x${i} = x[${key}], v${i} = ${free ? `x${i} === undefined ? undefined : ` : ""}${part.take("x" + i)};
          if (v${i} === undefined${free ? ` && (x${i} !== undefined || ${key} in x)` : ""}) return;`)}
        if (!wide) { let n = 0; for (const name in x) n++; if (n !== ${parts.length}${all(free, part => ` - (v${parts.indexOf(part)} === undefined)`)}) return; }
        ${build(part => "v" + parts.indexOf(part))}`,
      build(({ key, part }, bare) => bare ? `a[${key}]` : part.clone(`a[${key}]`)),
      `if (b === null || typeof b !== "object" || Array.isArray(b)) return false;
        let n = 0; for (const name in b) n++;
        return n === ${parts.length}${all(free, ({ key }) => ` - (a[${key}] === undefined)`)}
          ${all(parts, ({ key, free, part }) => ` && ${free ? `(a[${key}] === undefined || ${part.same(`a[${key}]`, `b[${key}]`)})` : part.same(`a[${key}]`, `b[${key}]`)}`)};`);
    }

    function list({ tuple, items, length, points }: Kind): Text | null {
      if (points || !tuple && (!items || !short(length) && items !== "any" && !flat(items)) || tuple && tuple.length > SHORT) return null;
      const parts = (tuple ?? (items && short(length) ? new Array<Kind>(Number(length)).fill(items) : items ? [items] : [])).map(part);
      if (!parts.every(part => part !== null)) return null;
      if (tuple || short(length)) return define(`if (!Array.isArray(x) || x.length !== ${parts.length}) return;
        ${all(parts, (part, i) => `const x${i} = x[${i}], v${i} = ${part.take("x" + i)}; if (v${i} === undefined || v${i} === null) return;`)}
        return [${parts.map((_, i) => "v" + i)}];`,
      `return [${parts.map((part, i) => part.clone(`a[${i}]`))}];`,
      `return Array.isArray(b) && b.length === ${parts.length}${all(parts, (part, i) => ` && ${part.same(`a[${i}]`, `b[${i}]`)}`)};`);
      const [each] = parts;
      return define(`if (!Array.isArray(x)${length === "*" ? "" : ` || x.length !== ${length}`}) return;
        const made = new Array(x.length);
        for (let i = 0; i < x.length; i++) { const y = x[i], v = ${each.take("y")}; if (v === undefined || v === null) return; made[i] = v; }
        return made;`,
      `const made = new Array(a.length); for (let i = 0; i < a.length; i++) made[i] = ${each.clone("a[i]")}; return made;`,
      `if (!Array.isArray(b) || a.length !== b.length) return false;
        for (let i = 0; i < a.length; i++) if (!(${each.same("a[i]", "b[i]")})) return false; return true;`);
    }

    function either(union: readonly Kind[]) {
      const parts = union.map(part), of = (kind: string) => parts.filter((_, i) => kindOf(union[i]) === kind);
      if (!parts.every(part => part !== null)) return null;
      const [lists, records] = [of("list"), of("record")].map(parts => parts.length > 1 ? walker : parts[0] ?? walker);
      const pick = (use: (part: Omit<Text, "take">) => string) => `a === null || typeof a !== "object" ? ${use({ clone: a => a, same: (a, b) => `${a} === ${b}` })} : Array.isArray(a) ? ${use(lists)} : ${use(records)}`;
      return define(all(parts, (part, i) => `const v${i} = ${part.take("x")}; if (v${i} !== undefined) return v${i};`),
        `return ${pick(part => part.clone("a"))};`, `return ${pick(part => part.same("a", "b"))};`);
    }

    function part(spec: Kind): Text | null {
      if (isAny(spec) || spec.union?.some(isAny)) return walker;
      if (spec.union) return either(spec.union);
      const kind = kindOf(spec);
      return kind === "scalar" ? scalar(spec) : spec.fields ? record(spec.fields) : kind === "list" ? list(spec) : null;
    }

    const row = part(spec);
    if (!row) return null;
    const make = weaver.weave<(walk: Walk, plain: (x: object) => boolean) => Access>(["walk", "plain"], `${code.join("\n")}
      return {
        read(c, i) { const a = c[0][i]; return a === null ? null : ${row.clone("a")}; },
        same(c, i, d, j) { const a = c[0][i], b = d[0][j]; return a === null || b === null ? a === b : ${row.same("a", "b")}; },
        move(c, i, d, j) { return (c[0][i] = d[0][j]) !== null; },
        write(c, i, x) { const wide = false, v = ${row.take("x")}; if (v === undefined || v === null) return false; c[0][i] = v; return true; },
        open(c, length) { const rows = c[0], list = new Array(length); for (let i = 0; i < length; i++) { const a = rows[i]; list[i] = a === null ? null : ${row.clone("a")}; } return list; },
        fill(c, list, skip, wide = false) {
          const rows = c[0];
          for (let i = 0; i < list.length; i++) {
            const x = list[i];
            if (x === null && skip(i)) continue;
            const v = ${row.take("x")};
            if (v === undefined || v === null) return false;
            rows[i] = v;
          }
          return true;
        },
        holds(c, list, from = 0, to = list.length) {
          const rows = c[0];
          for (let i = from; i < to; i++) { const a = rows[i], b = list[i]; if (a === null || b === null ? a !== b : !(${row.same("a", "b")})) return false; }
          return true;
        },
      };`);
    return make ? make(walk, plain) : weaver.rows?.({ spec, walk, plain, kindOf, SHORT }) ?? null;
  }

  function rowsOf(spec: Kind): Layout | null {
    if (scalars.includes(spec) || spec === "sound") return null;
    const key = typeof spec === "string" ? walk : spec;
    let known = layouts.get(key);
    if (known === undefined) {
      const made = compile(spec);
      layouts.set(key, known = made && Object.freeze<Layout>({ key: "rows " + JSON.stringify(spec), rows: spec, fields: [[null, -3]], widths: [-3], cols: 0, bare: false, loose: true, ...made }));
    }
    return known;
  }

  function guess(samples: readonly unknown[], depth = 0): Kind {
    const there = samples.filter(x => x !== undefined && x !== null), kinds = new Set(there.map(x => Array.isArray(x) ? "list" : typeof x)), [kind] = kinds;
    let spec: Shape | string = "any";
    if (kinds.size === 1 && scalars.includes(kind)) spec = kind;
    else if (kinds.size === 1 && kind === "list" && depth < DEEP) {
      const items = guess(there.flatMap(x => (x as readonly unknown[]).slice(0, SAMPLES)), DEEP);
      if (scalars.includes(items)) spec = { length: "*", items };
    } else if (kinds.size === 1 && kind === "object" && depth < DEEP && !there.some(whole)) {
      const names = [...new Set(there.flatMap(x => Object.keys(Object(x))))];
      if (names.length <= WIDE) spec = { fields: Object.fromEntries(names.map(name => [name, guess(there.map(x => (x as Readonly<Record<string, unknown>>)[name]), depth + 1)])) };
    }
    if (spec !== "any" && samples.includes(null)) spec = { union: [spec, { literal: null }] as Kind[] };
    return (samples.includes(undefined) ? { optional: spec } : spec) as Kind;
  }

  const guesses = new Map<string, Kind>();
  function rowsLike(list: readonly unknown[]) {
    const spec = guess(Array.from({ length: SAMPLES }, (_, k) => list[Math.floor(k * list.length / SAMPLES)] ?? list[0])), key = JSON.stringify(spec);
    if (guesses.size >= 1000) guesses.clear();
    if (!guesses.has(key)) guesses.set(key, spec);
    return rowsOf(guesses.get(key) ?? spec);
  }

  return { rowsOf, rowsLike };
};
