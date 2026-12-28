import { texture, type Numbers, type Picture, type Size, type Vector2 } from "@gemma/core";
import { again, exporting, soon, ticking } from "@gemma/core/internal.ts";
import { columnOf } from "./internal.ts";
import { flatten, type Image } from "./matte-pixels.ts";
import { ready, told, type About, type Fetched } from "./model-card.ts";
import { faultOf, helper } from "./onnx-helper.ts";
import { missing, obtain, parts } from "./onnx-runtime.ts";
import { fromRecord, order, software } from "./pass.ts";
import { resample, resampling } from "./resample.ts";
import { foreseePass, shaded } from "./shading.ts";
import type { Part } from "./onnx-files.ts";
import type { Reply } from "./onnx-job.ts";

export interface Order extends Image { readonly module: string; readonly gpu: boolean }
export interface Eye extends About, Fetched { readonly module: string; parts(): readonly Part[] }
interface Waiting { readonly picture: Image; resolve(found: Float32Array): void; reject(error: unknown): void }
interface Look { readonly image: Picture; readonly small: Picture; readonly left: number; readonly at: number }
interface Asked { readonly turn: string; readonly image: Picture; readonly small: Picture; readonly at: number }
interface State { readonly looks: readonly Look[]; readonly asked: Asked | null; readonly mark: string; readonly known: readonly number[] | null; readonly gain: Vector2; readonly at: number; readonly shown: Picture | null; readonly still: number }
export interface Seen { readonly image?: Picture | null; readonly depthMap?: Picture | null; readonly state?: State | null }

const { ceil, exp, floor, max, min, round, sqrt } = Math;
export const nearest = 500, farthest = 5000;
const patch = 14, area = (28 * patch) ** 2, longest = 60, late = 2, cells = 24, most = 200, rest = 6, faint = 0.5, tight = 0.03, calm = 1.5;

const code = `input image: texture;
input small: texture;
input found: texture;
input before: texture;
input gain: vec2f;
input known: f32;
fn nearness(far: f32) -> f32 { return (1.0 / far - 1.0 / ${farthest}.0) / (1.0 / ${nearest}.0 - 1.0 / ${farthest}.0); }
fn draw(at: vec2f) -> vec4f {
  let here = textureLoad(image, vec2i(at), 0);
  if (here.a < 0.5) { return vec4f(${farthest}.0); }
  let tone = displayRGB(here.rgb / here.a);
  let room = vec2i(textureDimensions(found));
  let place = at / size * vec2f(room) - 0.5;
  let first = floor(place);
  var sum = 0.0;
  var total = 0.0;
  for (var y = -1; y < 3; y++) {
    for (var x = -1; x < 3; x++) {
      let spot = vec2i(first) + vec2i(x, y);
      let to = clamp(spot, vec2i(0), room - 1);
      let away = place - vec2f(spot);
      let c = textureLoad(small, to, 0);
      let gap = displayRGB(c.rgb / max(c.a, 1e-5)) - tone;
      let weight = exp(-0.7 * dot(away, away)) * (exp(-40.0 * dot(gap, gap)) + 0.002);
      sum += weight * textureLoad(found, to, 0).r;
      total += weight;
    }
  }
  var near = gain.x * sum / total + gain.y;
  if (known > 0.0) {
    let last = nearness(textureLoad(before, vec2i(at / size * vec2f(textureDimensions(before))), 0).r);
    near = mix(last, near, mix(0.35, 1.0, smoothstep(0.01, 0.04, abs(near - last))));
  }
  return vec4f(1.0 / mix(1.0 / ${farthest}.0, 1.0 / ${nearest}.0, clamp(near, 0.0, 3.0)));
}`;
const format = { format: "r32f" } as const;

let gpu = true, hired: { readonly module: string; ask(waiting: Waiting): void } | undefined;
function hire(module: string) {
  const waits: Waiting[] = [];
  function failed(left: readonly Waiting[], error: string) {
    if (gpu) left.forEach(repeat);
    else for (const { reject } of left) reject(faultOf(error, "The model"));
    gpu = false;
  }
  const repeat = (waiting: Waiting) => queueMicrotask(() => askOf(module, waiting));
  const child = helper<Reply<Float32Array>>(new URL("./depth-job.ts", import.meta.url), {
    heard({ result, error = "", retry }) {
      const one = waits.shift();
      if (result) one?.resolve(result);
      else if (retry && one) failed([one], error);
      else one?.reject(error);
    },
    ended(error, clean) {
      if (hired === own) hired = undefined;
      const left = waits.splice(0);
      if (clean) left.forEach(repeat);
      else if (left.length) failed(left, error);
    },
  });
  const own = { module, ask(waiting: Waiting) {
    waits.push(waiting);
    child.send({ module, gpu: gpu && !software(), ...waiting.picture } satisfies Order);
  } };
  return hired = own;
}
function askOf(module: string, waiting: Waiting) {
  (hired?.module === module ? hired : hire(module)).ask(waiting);
}

export function eyeOf({ file, ...about }: About & { readonly name: string; readonly file: Parameters<typeof missing>[0][number]; readonly module: string }): Eye {
  return { ...about, missing: () => missing([file]), parts: () => parts([file]), async open(report) {
    await obtain([file], report);
    return true;
  } };
}

const answers = new Map<string, { readonly found?: Float32Array; readonly error?: unknown }>();
function ask(module: string, picture: Image) {
  const turn = crypto.randomUUID(), { promise, resolve, reject } = Promise.withResolvers<Float32Array>();
  answers.set(turn, {});
  for (const old of answers.keys()) if (answers.size > most) answers.delete(old);
  askOf(module, { picture, resolve, reject });
  return { turn, done: promise.then(found => { answers.set(turn, { found }); }, error => { answers.set(turn, { error }); }) };
}

export function sizeFor({ width, height }: Size): Vector2 {
  const share = sqrt(area / width / height), side = (n: number) => patch * max(1, min(longest, round(n * share / patch)));
  return [side(width), side(height)];
}

function look(image: Picture) {
  const small = resample(image, sizeFor(image));
  order(small, "rgba8");
  return { image, small };
}

function bytesOf(small: Picture): Image & { readonly mark: string } {
  const { width, height } = small, data = flatten({ data: columnOf(small, "rgba8") });
  return { width, height, data, mark: `${width} ${Bun.hash(data)}` };
}

function gridOf(found: Float32Array, { width, height }: Size) {
  return Array.from({ length: cells * cells }, (_, i) => {
    const x = floor((i % cells + 0.5) * width / cells), y = floor((floor(i / cells) + 0.5) * height / cells);
    let sum = 0;
    for (const [u, v] of [[-3, -3], [3, -3], [-3, 3], [3, 3]]) sum += found[min(height - 1, max(0, y + v)) * width + min(width - 1, max(0, x + u))] / 4;
    return sum;
  });
}

function fitted(grid: Numbers, known: Numbers): Vector2 | null {
  let weights = grid.map(() => 1), a = 0, b = 0, sure = 0;
  for (let round = 0; round < 8; round++) {
    let w = 0, x = 0, y = 0, xx = 0, xy = 0;
    grid.forEach((n, i) => { const k = weights[i], m = known[i]; w += k, x += k * n, y += k * m, xx += k * n * n, xy += k * n * m; });
    a = (w * xy - x * y) / (w * xx - x * x);
    b = (y - a * x) / w;
    if (!(a > 0 && a < Infinity)) return null;
    weights = grid.map((n, i) => 1 / (1 + ((a * n + b - known[i]) / tight) ** 2));
    sure = weights.reduce((sum, k) => sum + k, 0) / weights.length;
  }
  return sure > 0.5 ? [a, b] : null;
}

function steadied(grid: Numbers, known: Numbers | null, seconds: number): { readonly gain: Vector2; readonly held: boolean } {
  const sorted = grid.toSorted((a, b) => a - b), low = sorted[floor(0.02 * sorted.length)], high = sorted[ceil(0.98 * sorted.length) - 1];
  const steep = 1 / max(faint, high - low), own: Vector2 = [steep, -low * steep], held = known && fitted(grid, known);
  if (!held) return { gain: own, held: false };
  const share = 1 - exp(-max(0, seconds) / calm);
  return { gain: [held[0] + share * (own[0] - held[0]), held[1] + share * (own[1] - held[1])], held: true };
}

function drawn({ image, small, at }: Omit<Asked, "turn">, found: Float32Array, old: State | null, depthMap: Picture | null) {
  const { width, height } = small, grid = gridOf(found, small), { gain, held } = steadied(grid, old?.known ?? null, at - (old?.at ?? at));
  const map = shaded(code, { size: [image.width, image.height], image, small, found: fromRecord(texture(), { width, height, data: found }), before: depthMap ?? small, gain, known: Number(held && !!depthMap) }, format).image;
  return { image, depthMap: map, known: grid.map(n => gain[0] * n + gain[1]), gain, at, shown: small };
}

const none: State = { looks: [], asked: null, mark: "", known: null, gain: [1, 0], at: 0, shown: null, still: 0 };

export async function depth({ image }: { readonly image: Picture | null }, last: Seen, eye: Eye) {
  if (!await ready(eye)) return null;
  told(null);
  foreseePass(() => [resampling("cubic")]);
  foreseePass(() => [code], format);
  if (!image) return { image, depthMap: null, state: null };
  if (eye.failed && !again()) throw eye.failed;
  eye.failed = undefined;
  const state = last.state ?? none, held = exporting() || !ticking();
  if (held || state.still >= rest) {
    const { small } = look(image), { mark, ...picture } = bytesOf(small);
    if (mark === state.mark && !state.asked) return { image, state: { ...state, looks: [] } };
    const at = performance.now() / 1000, { turn, done } = ask(eye.module, picture);
    if (!held) {
      soon();
      return { state: { ...state, looks: [], asked: { turn, image, small, at }, mark, still: 0 } };
    }
    await done;
    const { found, error } = answers.get(turn) ?? {};
    answers.delete(turn);
    if (!found) throw eye.failed = error;
    const { depthMap, image: own, ...made } = drawn({ image, small, at }, found, last.state ?? null, last.depthMap ?? null);
    return { image: own, depthMap, state: { ...made, mark, looks: [], asked: null, still: 0 } };
  }
  soon();
  const now = performance.now() / 1000;
  let { asked, mark, still } = state, made: Partial<ReturnType<typeof drawn>> = {};
  const looks = [...state.looks.map(one => ({ ...one, left: one.left - 1 })), { ...look(image), left: late, at: now }], answer = asked && answers.get(asked.turn);
  if (asked && !answer) mark = "", asked = null;
  if (asked && (answer?.found || answer?.error)) {
    answers.delete(asked.turn);
    if (!answer.found) throw eye.failed = answer.error;
    made = drawn(asked, answer.found, state, last.depthMap ?? null);
    asked = null;
  }
  const first = looks.findLastIndex(({ left }) => left <= 0);
  if (first >= 0 && !asked) {
    const [{ image, small, at }] = looks.splice(0, first + 1).slice(-1), { mark: own, ...picture } = bytesOf(small);
    still = own === mark ? still + 1 : 0;
    if (still) made = { ...made, image };
    else asked = { turn: ask(eye.module, picture).turn, image, small, at };
    mark = own;
  } else if (first > 0) looks.splice(0, first);
  const { image: own, depthMap, ...more } = made;
  return { ...own && { image: own }, ...depthMap && { depthMap }, state: { ...state, ...more, looks, asked, mark, still } };
}
