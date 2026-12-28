const high = new Uint32Array(Float64Array.of(1).buffer)[0] ? 0 : 1;
const bits = 11, size = 1 << bits, mask = size - 1;

export function numericOrder(keys: Float64Array, falling: boolean) {
  const { length } = keys, words = new Uint32Array(keys.buffer, keys.byteOffset, length * 2);
  const low = new Uint32Array(length), top = new Uint32Array(length), reverse = falling ? -1 : 0;
  let rows = new Uint32Array(length), spare = new Uint32Array(length);
  let changesLow = 0, changesHigh = 0;
  for (let i = 0; i < length; i++) {
    const key = keys[i], upper = words[2 * i + high], lower = words[2 * i + 1 - high];
    const flip = (upper >> 31) ^ reverse;
    top[i] = key !== key ? -1 : key === 0 ? 0x80000000 ^ reverse : upper ^ ((upper >> 31) | 0x80000000) ^ reverse;
    low[i] = key !== key ? -1 : key === 0 ? reverse : lower ^ flip;
    changesLow |= low[i] ^ low[0];
    changesHigh |= top[i] ^ top[0];
    rows[i] = i;
  }
  const bins = new Uint32Array(size);
  function sort(word: Uint32Array, changes: number) {
    for (let shift = 0; shift < 32; shift += bits) {
      if (!((changes >>> shift) & mask)) continue;
      bins.fill(0);
      for (let i = 0; i < length; i++) bins[(word[i] >>> shift) & mask]++;
      for (let k = 0, start = 0; k < size; k++) {
        const count = bins[k];
        bins[k] = start;
        start += count;
      }
      for (let i = 0; i < length; i++) {
        const at = rows[i];
        spare[bins[(word[at] >>> shift) & mask]++] = at;
      }
      const previous = rows;
      rows = spare;
      spare = previous;
    }
  }
  sort(low, changesLow);
  sort(top, changesHigh);
  return rows;
}
