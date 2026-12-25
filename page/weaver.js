const kinds = ["number", "string", "boolean"];

function cells({ fields, cols, loose, plain, sizeOf }) {
  const bare = fields[0][0] === null, parts = fields.map(([name, width], f) => ({ name, f, width, size: sizeOf(width), kind: width > 0 ? "number" : kinds[-width] })), [first] = parts;
  const none = loose ? value => value === (first.width < 0 ? null : Infinity) : value => value === undefined || value !== value;
  const fits = (x, { kind }) => loose && x === null || (kind === "number" ? Number.isFinite(x) : typeof x === kind);
  const shown = (value, { kind }) => !loose ? value : kind === "number" ? value === value ? value : null : value ?? null;
  const there = (c, i) => !none(c[0][i * first.size]);

  function every(part, x, test) {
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
  function all(x, test) {
    if (bare) return every(first, x, test);
    if (x === null || typeof x !== "object" || !plain.has(Object.getPrototypeOf(x))) return false;
    if (Object.keys(x).length !== parts.length) return false;
    for (const part of parts) if (!every(part, x[part.name], test)) return false;
    return true;
  }
  function one({ width }, get) {
    if (width <= 0) return get(0);
    if (!cols) {
      const list = new Array(width);
      for (let k = 0; k < width; k++) list[k] = get(k);
      return list;
    }
    return Array.from({ length: width / cols }, (_, r) => Array.from({ length: cols }, (_, k) => get(r * cols + k)));
  }
  function made(get) {
    if (bare) return one(first, k => get(first, k));
    const x = {};
    for (const part of parts) x[part.name] = one(part, k => get(part, k));
    return x;
  }

  const read = (c, i) => there(c, i) ? made((part, k) => shown(c[part.f][i * part.size + k], part)) : null;
  const holds = (c, i, x) => all(x, (x, part, k) => x === shown(c[part.f][i * part.size + k], part));
  const tidy = (x, { kind }, none) => x === null ? none : kind === "number" ? x + 0 : x;
  function write(c, i, x) {
    if (!all(x, fits)) return false;
    return all(x, (x, part, k) => {
      c[part.f][i * part.size + k] = tidy(x, part, part.kind === "number" ? NaN : undefined);
      return true;
    });
  }
  return {
    read, write,
    same(c, i, d, j) {
      for (const { f, size, kind } of parts) for (let k = 0; k < size; k++) {
        const a = c[f][i * size + k], b = d[f][j * size + k];
        if (kind === "number" ? !Object.is(a, b) : a !== b) return false;
      }
      return true;
    },
    move(c, i, d, j) {
      for (const { f, size } of parts) for (let k = 0; k < size; k++) c[f][i * size + k] = d[f][j * size + k];
      return there(c, i);
    },
    copy(x) {
      if (!all(x, fits)) return false;
      return made(({ name, width, ...part }, k) => {
        const own = bare ? x : x[name];
        return tidy(width <= 0 ? own : cols ? own[Math.floor(k / cols)][k % cols] : own[k], part, null);
      });
    },
    open: (c, length) => Array.from({ length }, (_, i) => read(c, i)),
    fill(c, list, skip) {
      for (let i = 0; i < list.length; i++) if (!(list[i] === null && skip(i)) && !write(c, i, list[i])) return false;
      return true;
    },
    holds(c, list, from = 0, to = list.length) {
      for (let i = from; i < to; i++) if (list[i] === null ? there(c, i) : !holds(c, i, list[i])) return false;
      return true;
    },
  };
}

function rows({ spec, walk, plain, kindOf, SHORT }) {
  const missing = v => v === undefined || v === null;
  const own = { clone: a => a, same: (a, b) => a === b };

  function scalar({ literal }, spec) {
    const fits = literal !== undefined ? x => x === literal : spec === "number" ? x => typeof x === "number" && x * 0 === 0 : x => typeof x === spec;
    return { ...own, take: x => !fits(x) ? undefined : typeof x === "number" ? x + 0 : x };
  }

  function record({ fields }) {
    const parts = Object.entries(fields).map(([key, spec]) => ({ key, free: !!spec.optional, part: part(spec.optional ?? spec) }));
    return {
      take(x, wide) {
        if (x === null || typeof x !== "object" || !plain(x)) return;
        const made = {};
        let count = parts.length;
        for (const { key, free, part } of parts) {
          const own = x[key], v = free && own === undefined ? undefined : part.take(own, wide);
          if (v !== undefined) made[key] = v;
          else if (!free || own !== undefined || key in x) return;
          else count--;
        }
        return wide || count === Object.keys(x).length ? made : undefined;
      },
      clone(a) {
        const made = {};
        for (const { key, part } of parts) if (a[key] !== undefined) made[key] = part.clone(a[key]);
        return made;
      },
      same(a, b) {
        if (b === null || typeof b !== "object" || Array.isArray(b)) return false;
        let count = parts.length;
        for (const { key, free, part } of parts) if (free && a[key] === undefined) count--; else if (!part.same(a[key], b[key])) return false;
        return count === Object.keys(b).length;
      },
    };
  }

  function list({ tuple, items, length }) {
    const short = tuple || length <= SHORT, parts = (tuple ?? (short ? new Array(length).fill(items) : [items])).map(part), at = i => short ? parts[i] : parts[0];
    return {
      take(x, wide) {
        if (!Array.isArray(x) || length !== "*" && x.length !== (short ? parts.length : length)) return;
        const made = new Array(x.length);
        for (let i = 0; i < x.length; i++) if (missing(made[i] = at(i).take(x[i], wide))) return;
        return made;
      },
      clone: a => a.map((item, i) => at(i).clone(item)),
      same: (a, b) => Array.isArray(b) && a.length === b.length && a.every((item, i) => at(i).same(item, b[i])),
    };
  }

  function either({ union }) {
    const parts = union.map(part), of = kind => parts.filter((_, i) => kindOf(union[i]) === kind);
    const [lists, records] = [of("list"), of("record")].map(parts => parts.length > 1 ? walk : parts[0] ?? walk);
    const pick = a => a === null || typeof a !== "object" ? own : Array.isArray(a) ? lists : records;
    return {
      take(x, wide) {
        for (const part of parts) {
          const v = part.take(x, wide);
          if (v !== undefined) return v;
        }
      },
      clone: a => pick(a).clone(a),
      same: (a, b) => pick(a).same(a, b),
    };
  }

  function part(spec) {
    if (spec === "any" || spec.union?.includes("any")) return walk;
    if (spec.union) return either(spec);
    const kind = kindOf(spec);
    return kind === "scalar" ? scalar(spec, spec) : kind === "record" ? record(spec) : list(spec);
  }

  const row = part(spec), clone = a => a === null ? null : row.clone(a), same = (a, b) => a === null || b === null ? a === b : row.same(a, b);
  function write([rows], i, x, wide = false) {
    const v = row.take(x, wide);
    if (missing(v)) return false;
    rows[i] = v;
    return true;
  }
  return {
    write,
    read: ([rows], i) => clone(rows[i]),
    same: ([a], i, [b], j) => same(a[i], b[j]),
    move: ([a], i, [b], j) => (a[i] = b[j]) !== null,
    open: ([rows], length) => Array.from({ length }, (_, i) => clone(rows[i])),
    fill(c, list, skip, wide) {
      for (let i = 0; i < list.length; i++) if (!(list[i] === null && skip(i)) && !write(c, i, list[i], wide)) return false;
      return true;
    },
    holds([rows], list, from = 0, to = list.length) {
      for (let i = from; i < to; i++) if (!same(rows[i], list[i])) return false;
      return true;
    },
  };
}

export const weaver = weave => ({ weave, cells, rows, all: true });
