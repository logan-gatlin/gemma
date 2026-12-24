const fromXyz = [
  [3.1341359, -1.6173863, -0.4906619],
  [-0.9787955, 1.9162543, 0.0334427],
  [0.0719554, -0.2289769, 1.4053860],
];
const steps = 4096;
const encode = n => n <= 0.0031308 ? 12.92 * n : 1.055 * n ** (1 / 2.4) - 0.055;
const levels = Uint8Array.from({ length: steps + 1 }, (_, i) => Math.round(255 * encode((i / steps) ** 2)));
const level = n => levels[n <= 0 ? 0 : n >= 1 ? steps : Math.round(Math.sqrt(n) * steps)];

const fixed = (view, at) => view.getInt32(at) / 65536;

function curve(view, at) {
  const kind = view.getUint32(at);
  let light;
  if (kind === 0x63757276) {
    const count = view.getUint32(at + 8), entry = i => view.getUint16(at + 12 + 2 * i);
    if (count === 0) light = x => x;
    else if (count === 1) light = x => x ** (entry(0) / 256);
    else light = x => {
      const place = x * (count - 1), i = Math.min(Math.floor(place), count - 2);
      return (entry(i) + (entry(i + 1) - entry(i)) * (place - i)) / 65535;
    };
  } else if (kind === 0x70617261) {
    const type = view.getUint16(at + 8), given = [1, 3, 4, 5, 7][type];
    if (!given) return null;
    const [g, a = 1, b = 0, c = 0, d, e = 0, f = 0] = Array.from({ length: given }, (_, i) => fixed(view, at + 12 + 4 * i));
    if (type < 3) light = x => (a * x + b >= 0 ? (a * x + b) ** g : 0) + c;
    else light = x => x >= d ? (a * x + b) ** g + e : c * x + f;
  } else return null;
  return Float64Array.from({ length: 256 }, (_, i) => light(i / 255));
}

function read(profile) {
  const view = new DataView(profile.buffer, profile.byteOffset, profile.byteLength), tags = new Map();
  if (view.getUint32(16) !== 0x52474220 || view.getUint32(20) !== 0x58595a20) return null;
  for (let i = 0, at = 132; i < view.getUint32(128); i++, at += 12) tags.set(profile.toString("latin1", at, at + 4), view.getUint32(at + 4));
  const names = ["r", "g", "b"];
  if (!names.every(n => tags.has(n + "XYZ") && tags.has(n + "TRC"))) return null;
  const curves = names.map(n => curve(view, tags.get(n + "TRC")));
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

export function toSrgb(data, profile) {
  let rules = null;
  try { rules = read(profile); } catch (error) { if (!(error instanceof RangeError)) throw error; }
  if (rules && !same(rules)) convert(data, rules);
}
