import { light } from "@gemma/core";

const fromXyz = [
  [3.1341359, -1.6173863, -0.4906619],
  [-0.9787955, 1.9162543, 0.0334427],
  [0.0719554, -0.2289769, 1.4053860],
];
const steps = 4096;
const levels = Uint8Array.from({ length: steps + 1 }, (_, i) => Math.round(255 * light.display((i / steps) ** 2)));
const level = n => levels[n <= 0 ? 0 : n >= 1 ? steps : Math.round(Math.sqrt(n) * steps)];

const fixed = (view, at) => view.getInt32(at) / 65536;

function curve(view, at, steps) {
  const kind = view.getUint32(at);
  let level;
  if (kind === 0x63757276) {
    const count = view.getUint32(at + 8), entry = i => view.getUint16(at + 12 + 2 * i);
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

function read(profile, steps) {
  const view = new DataView(profile.buffer, profile.byteOffset, profile.byteLength), tags = new Map();
  if (view.getUint32(16) !== 0x52474220 || view.getUint32(20) !== 0x58595a20) return null;
  for (let i = 0, at = 132; i < view.getUint32(128); i++, at += 12) tags.set(profile.toString("latin1", at, at + 4), view.getUint32(at + 4));
  const names = ["r", "g", "b"];
  if (!names.every(n => tags.has(n + "XYZ") && tags.has(n + "TRC"))) return null;
  const curves = names.map(n => curve(view, tags.get(n + "TRC"), steps));
  if (!curves.every(Boolean)) return null;
  const primaries = names.map(n => [8, 12, 16].map(at => fixed(view, tags.get(n + "XYZ") + at)));
  const matrix = fromXyz.map(row => primaries.map(xyz => row.reduce((sum, n, i) => sum + n * xyz[i], 0)));
  return { curves, matrix };
}

function convert(data, { curves: [red, green, blue], matrix: [[a, b, c], [d, e, f], [g, h, i]] }) {
  for (let at = 0; at < data.length; at += 4) {
    const x = red[data[at]], y = green[data[at + 1]], z = blue[data[at + 2]];
    data[at] = level(a * x + b * y + c * z);
    data[at + 1] = level(d * x + e * y + f * z);
    data[at + 2] = level(g * x + h * y + i * z);
  }
}

function same(rules) {
  const stops = Array.from({ length: 18 }, (_, i) => 15 * i);
  const all = Uint8Array.from(stops.flatMap(r => stops.flatMap(g => stops.flatMap(b => [r, g, b, 255]))));
  const seen = all.slice();
  convert(seen, rules);
  return seen.every((n, i) => Math.abs(n - all[i]) <= 1);
}

function rulesOf(profile, steps) {
  try { return read(profile, steps); } catch (error) { if (!(error instanceof RangeError)) throw error; }
}

export function toSrgb(data, profile) {
  const rules = rulesOf(profile, 256);
  if (rules && !same(rules)) convert(data, rules);
}

export function toLight(profile) {
  const rules = profile && rulesOf(profile, 65536);
  return rules && !same(rulesOf(profile, 256)) ? rules : { curves: Array(3).fill(Float64Array.from({ length: 65536 }, (_, i) => light.linear(i / 65535))), matrix: null };
}

const times = (a, b) => a.map(row => b[0].map((_, i) => row.reduce((sum, n, k) => sum + n * b[k][i], 0)));
const flip = m => m[0].map((_, i) => m.map(row => row[i]));
const over = ([a, b, c], [d, e, f]) => [b * f - c * e, c * d - a * f, a * e - b * d];
function inverse([x, y, z]) {
  const across = over(y, z), size = x.reduce((sum, n, i) => sum + n * across[i], 0);
  return flip([across, over(z, x), over(x, y)].map(row => row.map(n => n / size)));
}
const eye = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];
const scaling = values => values.map((n, i) => values.map((_, k) => i === k ? n : 0));
const seenBy = white => times(eye, flip([white])).flat();

export function lightFrom(primaries) {
  const [red, green, blue, white] = primaries.map(([x, y]) => [x / y, 1, (1 - x - y) / y]), colors = flip([red, green, blue]), seen = seenBy(white);
  const mixed = times(colors, scaling(times(inverse(colors), flip([white])).flat()));
  const adapted = times(inverse(eye), times(scaling(seenBy([0.9642, 1, 0.8249]).map((n, i) => n / seen[i])), eye));
  const matrix = times(fromXyz, times(adapted, mixed));
  if (!matrix.flat().every(Number.isFinite)) return null;
  return matrix.every((row, i) => row.every((n, k) => Math.abs(n - (i === k)) < 0.002)) ? null : matrix;
}
