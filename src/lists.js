(() => {
  "use strict";
  const LONG = 64, WIDE = 16;
  const holes = new WeakSet(), nests = new WeakSet(), views = new WeakMap(), owners = new WeakMap(), lent = new Map();

  const bytes = ({ buffer, byteOffset, byteLength }) => new Uint8Array(buffer, byteOffset, byteLength);

  const row = (data, k, n) => n === 3 ? [data[k], data[k + 1], data[k + 2]] : n === 2 ? [data[k], data[k + 1]]
    : n === 4 ? [data[k], data[k + 1], data[k + 2], data[k + 3]] : [...data.subarray(k, k + n)];

  function fill(data, k, items, n) {
    if (!Array.isArray(items) || items.length !== n) return false;
    for (let i = 0; i < n; i++) {
      const x = items[i];
      if (typeof x !== "number" || !Number.isFinite(x)) return false;
      data[k + i] = x + 0;
    }
    return true;
  }

  function holds(data, k, items, n) {
    if (!Array.isArray(items) || items.length !== n) return false;
    for (let i = 0; i < n; i++) if (items[i] !== data[k + i]) return false;
    return true;
  }

  class Packed {
    constructor(data, rows, cols, holed) {
      this.data = data;
      this.rows = rows;
      this.cols = cols;
      this.size = (rows || 1) * (cols || 1);
      this.length = data.length / this.size;
      if (holed) holes.add(this);
      Object.freeze(this);
    }
    at(i) {
      const { data, rows, cols, size } = this, k = i * size, first = data[k];
      if (!(first < Infinity)) return null;
      if (!rows) return first;
      if (!cols) return row(data, k, rows);
      const matrix = [];
      for (let at = k; at < k + size; at += cols) matrix.push(row(data, at, cols));
      return matrix;
    }
    first() {
      let i = 0;
      while (this.at(i) === null) i++;
      return this.at(i);
    }
    open() {
      if (!this.rows && !holes.has(this)) return [...this.data];
      const { length } = this, list = new Array(length);
      for (let i = 0; i < length; i++) list[i] = this.at(i);
      if (holes.has(this)) holes.add(list);
      return list;
    }
    holds(list) {
      const { data, rows, cols, size, length } = this;
      if (list.length !== length) return false;
      if (!rows && !holes.has(this)) return holds(data, 0, list, length);
      for (let i = 0, k = 0; i < length; i++, k += size) {
        const item = list[i];
        if (item === null || !rows) {
          if (item !== this.at(i)) return false;
        } else if (!cols) {
          if (!holds(data, k, item, rows)) return false;
        } else {
          if (!Array.isArray(item) || item.length !== rows) return false;
          for (let r = 0; r < rows; r++) if (!holds(data, k + r * cols, item[r], cols)) return false;
        }
      }
      return true;
    }
    equals({ data, rows, cols }) {
      if (data === this.data) return true;
      return rows === this.rows && cols === this.cols && data.length === this.data.length && Buffer.from(bytes(data)).equals(bytes(this.data));
    }
    matches(i, other, j) {
      const { data, rows, cols, size } = this, { data: theirs } = other;
      if (rows !== other.rows || cols !== other.cols) return false;
      for (let a = i * size, b = j * size, end = a + size; a < end; a++, b++)
        if (data[a] !== theirs[b] && (data[a] === data[a] || theirs[b] === theirs[b])) return false;
      return true;
    }
  }

  const isPacked = value => value instanceof Packed;
  const isHoled = value => value !== null && typeof value === "object" && holes.has(value);
  const isNested = value => value !== null && typeof value === "object" && nests.has(value);
  const twin = ({ data, rows, cols }, holed) => new Packed(data, rows, cols, holed);

  function pack(list, empties = holes.has(list)) {
    const { length } = list;
    if (length < LONG) return;
    const owner = owners.get(list);
    if (owner?.holds(list)) return owner;
    let i = 0;
    while (i < length && list[i] === null) i++;
    if (i && !empties || i === length) return;
    const first = list[i];
    const rows = Array.isArray(first) ? first.length : 0, cols = rows && Array.isArray(first[0]) ? first[0].length : 0;
    if (Array.isArray(first) ? !rows || Array.isArray(first[0]) && !cols : typeof first !== "number") return;
    if (rows > WIDE || cols > WIDE) return;
    const size = (rows || 1) * (cols || 1), data = new Float64Array(length * size);
    let holed = false;
    for (let i = 0, k = 0; i < length; i++, k += size) {
      const item = list[i];
      if (item === null) {
        if (!empties) return;
        holed = true;
        data.fill(NaN, k, k + size);
      } else if (!rows) {
        if (typeof item !== "number" || !Number.isFinite(item)) return;
        data[k] = item + 0;
      } else if (!cols) {
        if (!fill(data, k, item, rows)) return;
      } else {
        if (!Array.isArray(item) || item.length !== rows) return;
        for (let r = 0; r < rows; r++) if (!fill(data, k + r * cols, item[r], cols)) return;
      }
    }
    return new Packed(data, rows, cols, holed);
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

  function seal(list) {
    for (const item of list) if (Array.isArray(item) && !Object.isFrozen(item)) Object.freeze(item);
    return Object.freeze(mark(list));
  }
  const gather = list => pack(list, true) ?? seal(list);
  const at = (list, i) => (isPacked(list) ? list.at(i) : list?.[i]) ?? null;
  const matches = (a, i, b, j, same) =>
    a === b && i === j || (isPacked(a) && isPacked(b) ? a.matches(i, b, j) : same(at(a, i), at(b, j)));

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

  function each(values, give, names = Object.keys(values)) {
    let copy;
    for (const name of names) {
      const value = values[name], list = give(value);
      if (list !== value) (copy ??= { ...values })[name] = list;
    }
    return copy ? Object.freeze(copy) : values;
  }

  return {
    LONG, isPacked, isHoled, isNested, bytes, pack, mark, seal, gather, at, matches, equal, open, lend, settle, twin,
    view: (values, names) => each(values, lend, names),
    bare: values => each(values, open),
    load: (data, rows, cols, holed) => new Packed(data, rows, cols, holed),
  };
})()
