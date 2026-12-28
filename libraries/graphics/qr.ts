const checks = [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, ...Array<number>(19).fill(28)];
const blocks = [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49];
const { abs, floor, min, max } = Math, span = (count: number) => Array.from({ length: count }, (_, i) => i);

const powers = new Uint8Array(512), logs = new Uint8Array(256);
for (let i = 0, value = 1; i < 255; i++) {
  powers[i] = powers[i + 255] = value;
  logs[value] = i;
  value = value << 1 ^ (value > 127 ? 0x11d : 0);
}
const times = (a: number, b: number) => a && b ? powers[logs[a] + logs[b]] : 0;

function divisorOf(length: number) {
  let divisor = [1];
  for (let i = 0; i < length; i++) divisor = [...divisor, 0].map((value, k) => value ^ times(divisor[k - 1] ?? 0, powers[i]));
  return divisor.slice(1);
}

function rest(data: readonly number[], divisor: readonly number[]) {
  const left = Array<number>(divisor.length).fill(0);
  for (const byte of data) {
    const factor = byte ^ left.shift()!;
    left.push(0);
    divisor.forEach((value, i) => { left[i] ^= times(value, factor); });
  }
  return left;
}

const marksOf = (version: number, side: number) => {
  if (version === 1) return [];
  const count = floor(version / 7) + 2, step = floor((version * 8 + count * 3 + 5) / (count * 4 - 4)) * 2;
  return [6, ...span(count - 1).map(i => side - 7 - step * (count - 2 - i))];
};

const masks: readonly ((x: number, y: number) => number)[] = [
  (x, y) => (x + y) % 2, (_, y) => y % 2, x => x % 3, (x, y) => (x + y) % 3, (x, y) => (floor(x / 3) + floor(y / 2)) % 2,
  (x, y) => x * y % 2 + x * y % 3, (x, y) => (x * y % 2 + x * y % 3) % 2, (x, y) => ((x + y) % 2 + x * y % 3) % 2,
];

function remainder(value: number, length: number, divisor: number) {
  let left = value << length;
  for (let bit = 31 - Math.clz32(left); bit >= length; bit = 31 - Math.clz32(left)) left ^= divisor << bit - length;
  return left;
}

function penalty(dark: Uint8Array, side: number) {
  let sum = 0;
  for (const [across, down] of [[1, side], [side, 1]]) for (let line = 0; line < side; line++) {
    let run = 0, before = -1, seen = 0;
    for (let i = 0; i < side; i++) {
      const now = dark[line * down + i * across];
      run = now === before ? run + 1 : 1;
      before = now;
      if (run === 5) sum += 3;
      else if (run > 5) sum++;
      seen = (seen << 1 | now) & 0x7ff;
      if (i > 9 && (seen === 0x5d0 || seen === 0x05d)) sum += 40;
    }
  }
  for (let y = 1; y < side; y++) for (let x = 1; x < side; x++) {
    const at = y * side + x;
    if (dark[at] === dark[at - 1] && dark[at] === dark[at - side] && dark[at] === dark[at - side - 1]) sum += 3;
  }
  const share = dark.reduce((sum, value) => sum + value, 0) / dark.length;
  return sum + 10 * floor(abs(share - 0.5) * 20);
}

export interface Code { readonly side: number; readonly dark: Uint8Array }
export const longest = 2331;

export function codeOf(text: string): Code | null {
  const bytes = new TextEncoder().encode(text), named = bytes.length === text.length ? 0 : 12;
  let version = 0, side = 0, room = 0, whole = 0;
  do {
    if (++version > 40) return null;
    side = version * 4 + 17;
    const marks = marksOf(version, side).length;
    whole = floor((side ** 2 - 192 - 31 - 2 * (side - 16) - (marks ? 25 * (marks ** 2 - 3) - 10 * (marks - 2) : 0) - (version > 6 ? 36 : 0)) / 8);
    room = whole - checks[version - 1] * blocks[version - 1];
  } while (named + 12 + (version > 9 ? 8 : 0) + 8 * bytes.length > 8 * room);
  const bits: number[] = [], put = (value: number, count: number) => { for (let i = count - 1; i >= 0; i--) bits.push(value >> i & 1); };
  if (named) put(0x71a, named);
  put(4, 4);
  put(bytes.length, version > 9 ? 16 : 8);
  for (const byte of bytes) put(byte, 8);
  put(0, min(4, 8 * room - bits.length));
  const data = span(Math.ceil(bits.length / 8)).map(i => span(8).reduce((byte, k) => byte << 1 | (bits[8 * i + k] ?? 0), 0));
  for (let filler = 0xec; data.length < room; filler ^= 0xfd) data.push(filler);

  const count = blocks[version - 1], length = checks[version - 1], divisor = divisorOf(length), short = floor(room / count), first = count - room % count;
  const parts = span(count).map(i => data.slice(i * short + max(0, i - first), (i + 1) * short + max(0, i + 1 - first))), ends = parts.map(part => rest(part, divisor));
  const words = [...span(short + 1).flatMap(i => parts.flatMap(part => part[i] ?? [])), ...span(length).flatMap(i => ends.map(end => end[i]))];

  const dark = new Uint8Array(side ** 2), fixed = new Uint8Array(side ** 2);
  const set = (x: number, y: number, on: boolean | number) => {
    if (x < 0 || y < 0 || x >= side || y >= side) return;
    dark[y * side + x] = Number(on);
    fixed[y * side + x] = 1;
  };
  for (const i of span(side)) {
    set(6, i, i % 2 === 0);
    set(i, 6, i % 2 === 0);
  }
  for (const [x, y] of [[3, 3], [side - 4, 3], [3, side - 4]]) for (const i of span(81)) {
    const dx = i % 9 - 4, dy = floor(i / 9) - 4, far = max(abs(dx), abs(dy));
    set(x + dx, y + dy, far !== 2 && far !== 4);
  }
  const marks = marksOf(version, side), last = marks.length - 1;
  marks.forEach((x, i) => marks.forEach((y, k) => {
    if (!i && !k || !i && k === last || i === last && !k) return;
    for (const j of span(25)) set(x + j % 5 - 2, y + floor(j / 5) - 2, max(abs(j % 5 - 2), abs(floor(j / 5) - 2)) !== 1);
  }));
  if (version > 6) {
    const sign = version << 12 | remainder(version, 12, 0x1f25);
    for (const i of span(18)) {
      set(side - 11 + i % 3, floor(i / 3), sign >> i & 1);
      set(floor(i / 3), side - 11 + i % 3, sign >> i & 1);
    }
  }
  const signed = (mask: number) => {
    const sign = (mask << 10 | remainder(mask, 10, 0x537)) ^ 0x5412, bit = (i: number) => sign >> i & 1;
    for (const i of span(6)) set(8, i, bit(i));
    set(8, 7, bit(6));
    set(8, 8, bit(7));
    set(7, 8, bit(8));
    for (let i = 9; i < 15; i++) set(14 - i, 8, bit(i));
    for (const i of span(8)) set(side - 1 - i, 8, bit(i));
    for (let i = 8; i < 15; i++) set(8, side - 15 + i, bit(i));
    set(8, side - 8, 1);
  };
  signed(0);
  let at = 0;
  for (let right = side - 1; right > 0; right -= 2) {
    if (right === 6) right = 5;
    for (const i of span(side)) for (const x of [right, right - 1]) {
      const y = right + 1 & 2 ? i : side - 1 - i;
      if (fixed[y * side + x]) continue;
      dark[y * side + x] = (words[at >> 3] ?? 0) >> 7 - (at & 7) & 1;
      at++;
    }
  }
  const plain = dark.slice();
  let best: Uint8Array = plain, least = Infinity;
  masks.forEach((mask, i) => {
    dark.set(plain);
    for (const k of span(side ** 2)) if (!fixed[k] && !mask(k % side, floor(k / side))) dark[k] ^= 1;
    signed(i);
    const cost = penalty(dark, side);
    if (cost < least) [best, least] = [dark.slice(), cost];
  });
  return { side, dark: best };
}

const most = 1600;
export function outline({ side, dark }: Code, x: number, y: number, size: number) {
  const unit = size / side, runs: string[] = [];
  for (const row of span(side)) for (let from = 0; from < side; from++) {
    if (!dark[row * side + from]) continue;
    let to = from;
    while (to < side && dark[row * side + to]) to++;
    runs.push(`M${(x + from * unit).toFixed(2)} ${(y + row * unit).toFixed(2)}h${((to - from) * unit).toFixed(2)}v${unit.toFixed(2)}h${((from - to) * unit).toFixed(2)}z`);
    from = to;
  }
  return span(Math.ceil(runs.length / most)).map(i => runs.slice(i * most, (i + 1) * most).join(""));
}
