import type { Vector2 } from "@gemma/core";
import { light } from "@gemma/core/internal.ts";
import { applied, each, flipped, inverse, product, three, toXyz, xyzOf, type Rows } from "./matrices.ts";

interface Rules { readonly curves: readonly [Float64Array, Float64Array, Float64Array]; readonly matrix: Rows }
const fromXyz: Rows = [
  [3.1341359, -1.6173863, -0.4906619],
  [-0.9787955, 1.9162543, 0.0334427],
  [0.0719554, -0.2289769, 1.4053860],
];
const steps = 4096;
const levels = Uint8Array.from({ length: steps + 1 }, (_, i) => Math.round(255 * light.display((i / steps) ** 2)));
const level = (n: number) => levels[n <= 0 ? 0 : n >= 1 ? steps : Math.round(Math.sqrt(n) * steps)];

const fixed = (view: DataView, at: number) => view.getInt32(at) / 65536;

function curve(view: DataView, at: number, steps: number) {
  const kind = view.getUint32(at);
  let level: (x: number) => number;
  if (kind === 0x63757276) {
    const count = view.getUint32(at + 8), entry = (i: number) => view.getUint16(at + 12 + 2 * i);
    if (count === 0) level = x => x;
    else if (count === 1) level = x => x ** (entry(0) / 256);
    else level = x => {
      const place = x * (count - 1), i = Math.min(Math.floor(place), count - 2);
      return (entry(i) + (entry(i + 1) - entry(i)) * (place - i)) / 65535;
    };
  } else if (kind === 0x70617261) {
    const type = view.getUint16(at + 8), given = [1, 3, 4, 5, 7][type];
    if (!given) return null;
    const [g, a = 1, b = 0, c = 0, d, e = 0, f = 0] = Array.from({ length: given }, (_, i) => fixed(view, at + 12 + 4 * i));
    if (type < 3) level = x => (a * x + b >= 0 ? (a * x + b) ** g : 0) + c;
    else level = x => x >= d ? (a * x + b) ** g + e : c * x + f;
  } else return null;
  return Float64Array.from({ length: steps }, (_, i) => level(i / (steps - 1)));
}

function read(profile: Buffer, steps: number): Rules | null {
  const view = new DataView(profile.buffer, profile.byteOffset, profile.byteLength), tags = new Map<string, number>();
  if (view.getUint32(16) !== 0x52474220 || view.getUint32(20) !== 0x58595a20) return null;
  for (let i = 0, at = 132; i < view.getUint32(128); i++, at += 12) tags.set(profile.toString("latin1", at, at + 4), view.getUint32(at + 4));
  const place = (tag: string) => tags.get(tag) ?? profile.length;
  const [red, green, blue] = three(i => curve(view, place("rgb"[i] + "TRC"), steps));
  const primaries = three(i => three(k => fixed(view, place("rgb"[i] + "XYZ") + 8 + 4 * k)));
  return red && green && blue && { curves: [red, green, blue], matrix: product(fromXyz, flipped(primaries)) };
}

function convert(data: Uint8Array, { curves: [red, green, blue], matrix: [[a, b, c], [d, e, f], [g, h, i]] }: Rules) {
  for (let at = 0; at < data.length; at += 4) {
    const x = red[data[at]], y = green[data[at + 1]], z = blue[data[at + 2]];
    data[at] = level(a * x + b * y + c * z);
    data[at + 1] = level(d * x + e * y + f * z);
    data[at + 2] = level(g * x + h * y + i * z);
  }
}

function same(rules: Rules) {
  const stops = Array.from({ length: 18 }, (_, i) => 15 * i);
  const all = Uint8Array.from(stops.flatMap(r => stops.flatMap(g => stops.flatMap(b => [r, g, b, 255]))));
  const seen = all.slice();
  convert(seen, rules);
  return seen.every((n, i) => Math.abs(n - all[i]) <= 1);
}

function rulesOf(profile: Buffer, steps: number): Rules | null {
  try { return read(profile, steps); } catch (error) { if (error instanceof RangeError) return null; throw error; }
}

export function toSrgb(data: Uint8Array, profile: Buffer) {
  const rules = rulesOf(profile, 256);
  if (rules && !same(rules)) convert(data, rules);
}

export function toLight(profile?: Buffer): { readonly curves: Rules["curves"]; readonly matrix: Rows | null } {
  const [rules, rough] = profile ? [65536, 256].map(steps => rulesOf(profile, steps)) : [];
  if (rules && rough && !same(rough)) return rules;
  const plain = Float64Array.from({ length: 65536 }, (_, i) => light.linear(i / 65535));
  return { curves: [plain, plain, plain], matrix: null };
}

const eye: Rows = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]], paper = applied(eye, [0.9642, 1, 0.8249]);

export function lightFrom([red, green, blue, white]: readonly [Vector2, Vector2, Vector2, Vector2]) {
  const seen = applied(eye, xyzOf(white)), adapted = product(inverse(eye), each(eye, (n, i) => n * paper[i] / seen[i]));
  const matrix = product(fromXyz, product(adapted, toXyz([red, green, blue], white)));
  if (!matrix.flat().every(Number.isFinite)) return null;
  return matrix.every((row, i) => row.every((n, k) => Math.abs(n - Number(i === k)) < 0.002)) ? null : matrix;
}
