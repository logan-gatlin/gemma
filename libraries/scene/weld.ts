import type { Plain } from "./coarse.ts";

const { ceil, imul, log2, min } = Math, portion = 8192, trial = 3 * portion, worth = 0.7;

function pick(data: Float32Array | null, count: number, kept: readonly number[]) {
  if (!data) return null;
  const wide = data.length / count, own = new Float32Array(new SharedArrayBuffer(4 * wide * kept.length));
  kept.forEach((corner, i) => { for (let k = 0; k < wide; k++) own[wide * i + k] = data[wide * corner + k]; });
  return own;
}

export function* welded({ count, columns }: Plain) {
  const lists = Object.values(columns).filter(data => data !== null).map(data => ({ words: new Uint32Array(data.buffer, data.byteOffset, data.length), wide: data.length / count }));
  const slots = new Int32Array(2 ** ceil(log2(2 * count))), index = new Uint32Array(new SharedArrayBuffer(4 * count)), kept: number[] = [];
  function same(a: number, b: number) {
    for (const { words, wide } of lists) for (let k = 0; k < wide; k++) if (words[wide * a + k] !== words[wide * b + k]) return false;
    return true;
  }
  function find(corner: number): number {
    let mix = 0;
    for (const { words, wide } of lists) for (let k = 0; k < wide; k++) {
      mix = imul(mix ^ words[wide * corner + k], 0x9e3779b1);
      mix ^= mix >>> 15;
    }
    for (let slot = mix & slots.length - 1; ; slot = slot + 1 & slots.length - 1) {
      if (!slots[slot]) return (slots[slot] = kept.push(corner)) - 1;
      if (same(kept[slots[slot] - 1], corner)) return slots[slot] - 1;
    }
  }
  for (let at = 0; at < count; at++) {
    index[at] = find(at);
    if (at + 1 === min(count, trial) && kept.length > worth * (at + 1)) return null;
    if (at % portion === portion - 1) yield;
  }
  return kept.length > worth * count ? null : { index, columns: Object.fromEntries(Object.entries(columns).map(([name, data]) => [name, pick(data, count, kept)])) as Plain["columns"] };
}
