import { points, type Kind, type Table, type Vector2, type Vector3 } from "@gemma/core";
import { atMost, clamp, keysOf, light, mustMatch, rangeOf, type Rows } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { about, fits, floats, fromRecord, isColumn, ranged, type Column } from "@gemma/graphics/pass.ts";
import { least as crowd } from "@gemma/motion/weights.ts";
import { fading, told, type Held } from "./dots.ts";
import { columnOf } from "./internal.ts";
import { boxIn, loosened, sizeIn, spanned } from "./laid.ts";
import { numbersOf, rangeIn } from "./moved.ts";
import { angles, run, steps, threeOf } from "./on-card.ts";
import { anglesOf, axesOf, emptied, has, isTable, most, plain, reach, seatsOf, usable, whole, type Name, type Settled } from "./places.ts";
import { turned } from "./rig.ts";

export type End = Settled | Vector3;
export type Progress = number | readonly (number | null)[] | Column;
type Shares = number | Float64Array | Column;
type Mix = (a: ArrayLike<number>, i: number, b: ArrayLike<number>, k: number, share: number, out: Rows, at: number) => void;
interface Side { readonly table: Settled | null; readonly data: Held; readonly many: 0 | 1 }
type Pair = readonly [low: Side, high: Side];
type Pairs = readonly (readonly [Name, Pair])[];
const { abs, cos, max, PI, sin } = Math, { linear, display } = light, widths: Readonly<Record<Name, number>> = { position: 3, rotation: 3, scale: 3, color: 4, opacity: 1 };

const toward = (from: number, to: number, share: number) => from + (to - from) * share;
const from = new Float64Array(4), to = new Float64Array(4), now = new Float64Array(4), way = new Float64Array(9);
function quaternion(data: ArrayLike<number>, at: number, out: Float64Array) {
  const a = data[at] * PI / 360, b = data[at + 1] * PI / 360, c = data[at + 2] * PI / 360, u = sin(a), v = sin(b), w = sin(c), x = cos(a), y = cos(b), z = cos(c);
  out[0] = u * y * z - x * v * w, out[1] = x * v * z + u * y * w, out[2] = x * y * w - u * v * z, out[3] = x * y * z + u * v * w;
  return out;
}
const mixes: Readonly<Record<Name, Mix>> = {
  position(a, i, b, k, share, out, at) {
    for (let n = 0; n < 3; n++) out[at + n] = toward(a[i + n], b[k + n], share);
  },
  rotation(a, i, b, k, share, out, at) {
    axesOf(turned(quaternion(a, i, from), quaternion(b, k, to), share, now), 0, way);
    anglesOf(way, out, at);
  },
  scale(a, i, b, k, share, out, at) {
    for (let n = 0; n < 3; n++) {
      const size = toward(a[i + n], b[k + n], share);
      out[at + n] = a[i + n] < 0 || b[k + n] < 0 ? size : max(0, size);
    }
  },
  color(a, i, b, k, share, out, at) {
    const part = clamp(share), before = a[i + 3] * (1 - part), after = b[k + 3] * part, all = before + after;
    for (let n = 0; n < 3; n++) out[at + n] = all ? display((linear(a[i + n]) * before + linear(b[k + n]) * after) / all) : a[i + n];
    out[at + 3] = all;
  },
  opacity(a, i, b, k, share, out, at) {
    out[at] = clamp(toward(a[i], b[k], share));
  },
};

const mixing = (width: number, body: string, also = "") => steps(["share", "shares", "lows", "highs", "x", "y", "z"], ["low", "high", "progress"], ["out"], `  let a = ${width}u * i * u32(settings.lows);
  let b = ${width}u * i * u32(settings.highs);
  let share = select(settings.share, progress[i * u32(settings.shares)], settings.shares > 0);
  if (share == 0 || share == 1) {
    for (var k = 0u; k < ${width}u; k++) { out[${width}u * i + k] = select(low[a + k], high[b + k], share == 1); }
    return;
  }
${body}`, also);
const threes = (made: string, also?: string) => mixing(3, `  let before = ${threeOf("low", "a")};
  let after = ${threeOf("high", "b")};
  let made = before + (after - before) * share;
  let own = ${made};
  for (var k = 0u; k < 3u; k++) { out[3u * i + k] = own[k]; }`, also);
const mixings: Readonly<Record<Name, string>> = {
  position: threes("made"),
  rotation: threes("turned(quaternion(before), quaternion(after), share)", `${angles}
fn quaternion(turn: vec3f) -> vec4f {
  let half = radians(turn - 720 * round(turn / 720)) / 2;
  let c = cos(half);
  let s = sin(half);
  return vec4f(s.x * c.y * c.z - c.x * s.y * s.z, c.x * s.y * c.z + s.x * c.y * s.z, c.x * c.y * s.z - s.x * s.y * c.z, c.x * c.y * c.z + s.x * s.y * s.z);
}
fn turned(a: vec4f, b: vec4f, share: f32) -> vec3f {
  let side = select(1.0, -1.0, dot(a, b) < -1e-5);
  let angle = acos(min(1, dot(a, b) * side));
  let long = sin(angle);
  let parts = select(vec2f(1 - share, share), vec2f(sin((1 - share) * angle), sin(share * angle)) / max(long, 1e-9), long > 1e-3);
  let q = normalize(a * parts.x + b * side * parts.y);
  let d = 2 * q * q;
  return angles(mat3x3f(vec3f(1 - d.y - d.z, 2 * (q.x * q.y + q.z * q.w), 2 * (q.x * q.z - q.y * q.w)),
    vec3f(2 * (q.x * q.y - q.z * q.w), 1 - d.x - d.z, 2 * (q.y * q.z + q.x * q.w)),
    vec3f(2 * (q.x * q.z + q.y * q.w), 2 * (q.y * q.z - q.x * q.w), 1 - d.x - d.y)));
}`),
  scale: threes("select(max(made, vec3f(0)), made, (before < vec3f(0)) | (after < vec3f(0)))"),
  color: mixing(4, `  let part = saturate(share);
  let before = low[a + 3u] * (1 - part);
  let after = high[b + 3u] * part;
  let made = displayRGB((linearRGB(${threeOf("low", "a")}) * before + linearRGB(${threeOf("high", "b")}) * after) / max(before + after, 1e-9));
  for (var k = 0u; k < 3u; k++) { out[4u * i + k] = select(low[a + k], made[k], before + after > 0); }
  out[4u * i + 3u] = before + after;`, light.wgsl),
  opacity: mixing(1, "  out[i] = saturate(low[a] + (high[b] - low[a]) * share);"),
};
foresee(() => Object.values(mixings));

const sideOf = (end: End, name: Name): Side => isTable(end) ? { table: end, data: columnOf(end, name), many: 1 } : { table: null, data: Float64Array.from(end), many: 0 };
const boxOf = ({ table, data }: Side): readonly Vector2[] => table ? boxIn(table) : Array.from(data as Float64Array, (n): Vector2 => [n, n]);
const spansBetween = (from: readonly Vector2[], to: readonly Vector2[], shares: Vector2) =>
  three((k): Vector2 => rangeOf(shares.flatMap(share => from[k].flatMap(a => to[k].map(b => toward(a, b, share))))));

function mixedOnCard(pairs: Pairs, progress: Shares, length: number) {
  const list = typeof progress === "number" ? null : progress;
  const shares: Vector2 = typeof progress === "number" ? [progress, progress] : rangeOf(isColumn(progress) ? progress.range ?? rangeIn(progress).read() : progress);
  if (max(...shares.map(abs)) >= reach.scale) return null;
  const made: Partial<Record<Name, Column>> = {};
  for (const [name, [low, high]] of pairs) {
    const make = () => run(mixings[name], length, [list ? 0 : shares[0], Number(!!list), low.many, high.many, 0, 0, 0], [floats(low.data), floats(high.data), list && floats(list)], { out: widths[name] * length }).out;
    const loose = loosened(low.data) + loosened(high.data) - 1;
    if (name === "position") {
      const box = spansBetween(boxOf(low), boxOf(high), shares);
      if (max(...box.flat().map(abs)) >= reach.position) return null;
      made.position = told(make(), { loose, box });
    } else if (name === "scale") {
      const from = sizeIn(low.data, length).spans, to = sizeIn(high.data, length).spans;
      const { longest, ...sizes } = spanned(spansBetween(from, to, shares).map((span, k): Vector2 => from[k][0] < 0 || to[k][0] < 0 ? span : [max(0, span[0]), max(0, span[1])]));
      if (longest >= reach.scale) return null;
      made.scale = told(make(), { loose, ...sizes });
    } else if (name === "opacity") {
      const from = fading(low.data), to = fading(high.data);
      made.opacity = told(make(), { faint: from.faint || to.faint, clear: from.clear && to.clear && shares[0] >= 0 && shares[1] <= 1 });
    } else made[name] = name === "color" ? ranged(make()) : told(make(), { loose: 1 });
  }
  return made;
}

function mixedHere(pairs: Pairs, progress: number | ArrayLike<number>, length: number) {
  return Object.fromEntries(pairs.map(([name, pair]) => {
    const width = widths[name], mix = mixes[name], made = new Float64Array(width * length), [low, high] = pair;
    const [from, to] = pair.map(({ table, data }) => table ? numbersOf(table, name) : data as Float64Array);
    for (let i = 0, at = 0; i < length; i++, at += width) {
      const share = typeof progress === "number" ? progress : progress[i], a = low.many * at, b = high.many * at;
      if (Number.isNaN(from[a] + to[b] + share)) made.fill(NaN, at, at + width);
      else if (share !== 0 && share !== 1) mix(from, a, to, b, share, made, at);
      else for (let n = 0; n < width; n++) made[at + n] = share ? to[b + n] : from[a + n];
    }
    return [name, made];
  }));
}

export function between(low: End, high: End, given: Progress, names: readonly [low: string, high: string, progress: string]): Settled {
  const tables = [low, high].filter((end): end is Settled => isTable(end)), [first, second] = tables, { length } = first;
  if (second) mustMatch([names[0], names[1]], first, second);
  if (typeof given !== "number") mustMatch([names[2], names[first === low ? 0 : 1]], given, first);
  atMost(length, most, "places");
  tables.forEach(usable);
  if (!length) return first;
  const progress = typeof given === "number" || isColumn(given) ? given : Float64Array.from(given, n => n ?? NaN);
  const holed = tables.some(seatsOf) || typeof progress === "object" && !isColumn(progress) && progress.includes(NaN);
  const pairs: (readonly [Name, Pair])[] = [], kept: { [name in Name]?: object } = {}, own = tables.map(table => about(plain(table) as Settled & { readonly points: Table<Kind> }));
  for (const name of keysOf(whole)) {
    const [here, there] = own.map(({ columns }) => columns[name]), [some, others] = tables.map(table => has(table, name));
    if (name !== "position" && !(second && (some && others || name === "rotation" && (some || others)))) {
      if (second && !some) kept[name] = there;
    } else if (holed || !second || here !== there && progress !== 0 && progress !== 1) pairs.push([name, [sideOf(low, name), sideOf(high, name)]]);
    else if (progress === 1) kept[name] = there;
  }
  const columns = pairs.flatMap(([, pair]) => pair.map(({ data }) => data));
  const onCard = pairs.length > 0 && !holed && (length >= crowd || isColumn(progress) || columns.some(isColumn)) && fits(length, ...columns.map(({ length }) => length), ...pairs.map(([name]) => widths[name] * length));
  const made = onCard && mixedOnCard(pairs, progress, length) || mixedHere(pairs, isColumn(progress) ? progress.read() : progress, length);
  const result = fromRecord(points({ ...own[1]?.points, ...own[0].points, ...whole }), { length, ...own[1]?.columns, ...own[0].columns, ...kept, ...made }) as unknown as Settled;
  return usable(holed ? emptied(result) : result);
}
