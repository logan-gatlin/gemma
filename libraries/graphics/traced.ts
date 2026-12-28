import type { Door, Picture, Size } from "@gemma/core";
import { exporting, light, soon, ticking } from "@gemma/core/internal.ts";
import { trace, type Traced } from "./follow-edges.ts";
import { foresee } from "./foresee.ts";
import type { Contour, Knot, Path } from "./knots.ts";
import { computeColumns, toneOf, tonesOf, type Column } from "./pass.ts";
import type { Answer, Order } from "./trace-worker.ts";

interface Job { readonly column: Column; readonly size: Size; readonly threshold: number; id?: number; answer?: Answer }
interface Wait { readonly turn: string; readonly image: Picture }
export interface State { readonly image: Picture | null; readonly threshold: number; readonly waits: readonly Wait[]; readonly shown: Picture | null; readonly solid: boolean }

const { ceil } = Math, { freeze } = Object, group = 256, ahead = 3, most = 500, megapixels = 64, quick = 2 ** 22;
const read = (body: string, tables: string) => `${light.wgsl}
struct Settings { stride: f32, count: f32, c: f32, d: f32 }
@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var picture: texture_2d<f32>;
${tables}
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.count)) { return; }
  let at = vec2u(4u * (i % u32(settings.stride)), i / u32(settings.stride));
  let size = textureDimensions(picture);
${body}
}`;
const looking = read(`  for (var x = at.x; x < min(at.x + 4u, size.x); x++) {
    if (textureLoad(picture, vec2u(x, at.y), 0).a < 0.5) { clear[0] = 1u; }
  }`, "@group(0) @binding(2) var<storage, read_write> clear: array<u32>;");
const reading = (tone: string) => read(`  var four = vec4f(0);
  for (var k = 0u; k < min(4u, size.x - at.x); k++) {
    let c = textureLoad(picture, at + vec2u(k, 0u), 0);
    four[k] = select(${tone}, c.a, clear[0] == 1u);
  }
  levels[i] = pack4x8unorm(four);
  if (i == 0u) { levels[u32(settings.count)] = clear[0]; }`, `@group(0) @binding(2) var<storage, read> clear: array<u32>;
@group(0) @binding(3) var<storage, read_write> levels: array<u32>;`);
export const foreseen = () => foresee(() => [looking, ...tonesOf().map(reading)]);

const jobs = new Map<string, Job>(), waiting = new Map<number, Job>(), pending = new WeakMap<Picture, Job>();
let port: ReturnType<typeof open> | undefined, serial = 0;

function open() {
  const connect: (url: URL) => Door<Order, Answer> & { unref?(): void } = Reflect.get(globalThis, Symbol.for("gemma.connect")), own = connect(new URL("./trace-worker.ts", import.meta.url));
  own.onmessage = ({ data }) => {
    const job = waiting.get(data.id);
    if (job) job.answer = data;
    waiting.delete(data.id);
  };
  own.unref?.();
  own.addEventListener("close", () => {
    if (port === own) port = undefined;
    for (const [id, job] of waiting) job.answer = { id, fault: "The tracing stopped" };
    waiting.clear();
  });
  return own;
}

function begin(image: Picture, threshold: number): Job {
  const { width, height } = image, size = { width, height }, stride = ceil(width / 4), count = stride * height;
  if (4 * count > megapixels * 2 ** 20) throw `This picture has more than ${megapixels} megapixels`;
  const given = { groups: ceil(count / group), numbers: Float32Array.of(stride, count, 0, 0), images: [image] };
  const { clear } = computeColumns({ ...given, code: looking, brief: { clear: 1 } });
  return { column: computeColumns({ ...given, code: reading(toneOf(image)), tables: [clear], columns: { levels: count + 1 } }).levels, size, threshold };
}

function levelsOf({ column, size: { width, height }, threshold }: Job) {
  const { buffer, byteOffset, byteLength } = column.read();
  return { data: new Uint8Array(buffer, byteOffset, byteLength - 4), width, height, threshold };
}

function send(job: Job) {
  const own = port ??= open(), levels = levelsOf(job);
  waiting.set(job.id = ++serial, job);
  own.postMessage({ id: serial, ...levels });
}

function pathOf({ knots, ends }: Traced): Path {
  let at = 0;
  return freeze({ contours: freeze(Array.from(ends, (end): Contour => {
    const own: Knot[] = [];
    for (; at < end; at += 6) own.push(freeze([knots[at], knots[at + 1], knots[at + 2], knots[at + 3], knots[at + 4], knots[at + 5]]));
    return freeze({ closed: true, knots: freeze(own) });
  })) });
}

const finished = ({ column }: Job, shown: Picture, found: Traced) => ({ path: pathOf(found), shown, solid: new Uint32Array(column.read().buffer, column.read().byteOffset + 4 * column.length - 4, 1)[0] === 0 });

export function traced(image: Picture, threshold: number, state: State | null | undefined): { readonly path?: Path; readonly state: State } | undefined {
  const known = state ?? { image: null, threshold, waits: [], shown: null, solid: true }, fresh = image !== known.image || threshold !== known.threshold;
  if (exporting() || !ticking() || !state && image.width * image.height <= quick) {
    if (!fresh && !known.waits.length) return;
    let job = pending.get(image);
    if (!job) pending.set(image, job = begin(image, threshold));
    const levels = levelsOf(job);
    pending.delete(image);
    const { path, ...seen } = finished(job, image, trace({ ...levels, threshold }));
    return { path, state: { image, threshold, waits: [], ...seen } };
  }
  let waits = known.waits.filter(({ turn }) => jobs.has(turn)), made: ReturnType<typeof finished> | undefined, { image: asked, threshold: cut } = known;
  if (!fresh && !known.waits.length) return;
  const lost = waits.length < known.waits.length, jobOf = (at: number) => jobs.get(waits[at]?.turn), first = jobOf(0);
  if (first?.answer) {
    const { found, fault } = first.answer, [{ turn, image }] = waits;
    jobs.delete(turn);
    if (!found) throw fault;
    made = finished(first, image, found);
    waits = waits.slice(1);
  }
  if (!jobOf(0)?.id) {
    const ready = waits.findLastIndex((_, at) => jobOf(at)?.column.isRead), job = jobOf(ready);
    if (job) {
      waits.slice(0, ready).forEach(({ turn }) => jobs.delete(turn));
      waits = waits.slice(ready);
      send(job);
    } else jobOf(0)?.column.desk.flush();
  }
  if ((fresh || lost) && waits.length < ahead) {
    const turn = crypto.randomUUID(), job = begin(image, threshold);
    job.column.order();
    jobs.set(turn, job);
    for (const old of jobs.keys()) if (jobs.size > most) jobs.delete(old);
    waits = [...waits, { turn, image }];
    asked = image, cut = threshold;
  }
  if (waits.length) soon();
  const { path, shown = known.shown, solid = known.solid } = made ?? {};
  return { ...path && { path }, state: { image: asked, threshold: cut, waits, shown, solid } };
}
