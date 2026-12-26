const { ceil, imul, log2, min } = Math, portion = 8192, trial = 3 * portion, worth = 0.7, most = 3_000_000, welds = new WeakMap();

class Weld {
  constructor({ count, columns }) {
    this.count = count;
    this.lists = Object.values(columns).filter(Boolean).map(data => ({ words: new Uint32Array(data.buffer, data.byteOffset, data.length), wide: data.length / count }));
    this.slots = new Int32Array(2 ** ceil(log2(2 * count)));
    this.index = new Uint32Array(new SharedArrayBuffer(4 * count));
    this.kept = [];
    this.at = 0;
  }
  same(a, b) {
    for (const { words, wide } of this.lists) for (let k = 0; k < wide; k++) if (words[wide * a + k] !== words[wide * b + k]) return false;
    return true;
  }
  find(corner) {
    const { lists, slots, kept } = this;
    let mix = 0;
    for (const { words, wide } of lists) for (let k = 0; k < wide; k++) {
      mix = imul(mix ^ words[wide * corner + k], 0x9e3779b1);
      mix ^= mix >>> 15;
    }
    for (let slot = mix & slots.length - 1; ; slot = slot + 1 & slots.length - 1) {
      if (!slots[slot]) return (slots[slot] = kept.push(corner)) - 1;
      if (this.same(kept[slots[slot] - 1], corner)) return slots[slot] - 1;
    }
  }
  go() {
    const { count, kept, index } = this, end = min(count, this.at + portion);
    for (; this.at < end; this.at++) index[this.at] = this.find(this.at);
    if (kept.length > worth * end && end >= min(count, trial)) return false;
    return end < count ? undefined : this;
  }
}

function pick(data, count, kept) {
  if (!data) return data;
  const wide = data.length / count, own = new Float32Array(new SharedArrayBuffer(4 * wide * kept.length));
  kept.forEach((corner, i) => { for (let k = 0; k < wide; k++) own[wide * i + k] = data[wide * corner + k]; });
  return own;
}

export function welded(surface) {
  const { count, columns } = surface;
  if (!welds.has(surface)) welds.set(surface, count > most || Object.values(columns).some(data => data?.desk) ? { made: surface } : {});
  const known = welds.get(surface);
  if (known.made) return known.made;
  if (!known.weld) {
    if (known.seen) known.weld = new Weld(surface);
    known.seen = true;
    return surface;
  }
  const done = known.weld.go();
  if (done === undefined) return surface;
  const { index, kept } = known.weld;
  known.weld = null;
  return known.made = done ? { ...surface, levels: [{ index, count, error: 0 }], columns: Object.fromEntries(Object.entries(columns).map(([name, data]) => [name, pick(data, count, kept)])) } : surface;
}
