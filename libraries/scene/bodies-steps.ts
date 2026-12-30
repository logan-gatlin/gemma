import type { Bounds, Door, Points, Vector3 } from "@gemma/core";
import { number, points, vector } from "@gemma/core/internal.ts";
import { fromRecord, isColumn } from "@gemma/graphics/pass.ts";
import type { Fall } from "./bodies-run.ts";
import { bodiesOf, driven, match, reformed, wide, type Form, type Gathered, type Rows } from "./bodies.ts";
import { numbersOf } from "./moved.ts";
import { pushed, type Pushing } from "./pushes.ts";

type Asked = Gathered["asked"];
interface Shapes { readonly stretch: Float32Array; readonly form: Int32Array; readonly known: readonly Form[] }
export interface Walls extends Shapes { readonly start: Float32Array }
export interface Bodies extends Shapes { readonly from: Int32Array; readonly fresh: Uint8Array | null; readonly states: Float32Array }
interface Rules { readonly gravity: Vector3; readonly floor: number; readonly bounce: number; readonly friction: number; readonly seconds: number }
export interface Settings extends Rules { readonly forces: readonly Pushing[] }
export interface Message extends Rules { readonly count: number; readonly wake: boolean; readonly ways: Float32Array | null; readonly walls: Walls | null; readonly bodies: Bodies | null }
interface Slot { readonly cells: Int32Array; readonly note: Uint8Array; readonly rows: Float32Array }
export type Order = { readonly world: string; readonly drop: true } | { readonly world: string; readonly drop?: undefined } & Slot & Message;
interface Job extends Slot { readonly step: number; readonly message: Message }
interface Entry { readonly jobs: Job[]; next?: number; used?: number }
interface Pose { readonly body: Float32Array; readonly id: Float64Array }
interface Last { readonly body: Float32Array | Float64Array; readonly id: Float32Array | Float64Array }
export interface State {
  readonly world: string | null; readonly step: number; readonly serial: number; readonly asked: Asked | null; readonly rows?: Rows | null; readonly named?: readonly string[] | null; readonly walls: Asked | null;
  readonly bodies: Points | null; readonly push: Points | null; readonly settings: readonly number[] | null; readonly frame?: Bounds | null; readonly turns?: number; readonly falls?: readonly Fall[]; readonly shown?: Fall | null;
}
interface Engine {
  readonly card: { wait(cells: Int32Array, cell: number, old: number): number; words(note: Uint8Array): string };
}
const { card }: Engine = Reflect.get(globalThis, Symbol.for("gemma.media")), connect: (url: URL) => Door<Order, never> & { unref?(): void } = Reflect.get(globalThis, Symbol.for("gemma.connect"));
const [DONE, LOST] = [1, 2], recent = 4, unused = 1000;
const worlds = new Map<string, Entry>();
let port: ReturnType<typeof connect> | undefined, sent = 0;

export function open() {
  if (port) return port;
  const own = port = connect(new URL("./bodies-worker.ts", import.meta.url));
  own.unref?.();
  own.addEventListener("close", () => {
    if (port === own) port = undefined;
    for (const { jobs } of worlds.values()) for (const { cells } of jobs) if (!Atomics.compareExchange(cells, 0, 0, LOST)) Atomics.notify(cells, 0);
    worlds.clear();
  });
  return own;
}

function jobFor(jobs: Job[], size: number): Slot {
  const old = jobs.length === recent ? jobs.shift() : null;
  if (old?.rows.length === size) return { ...old, cells: old.cells.fill(0) };
  const shared = new SharedArrayBuffer(4112 + 4 * size);
  return { cells: new Int32Array(shared, 0, 4), note: new Uint8Array(shared, 16, 4096), rows: new Float32Array(shared, 4112) };
}

function send(world: string, entry: Entry, step: number, message: Message) {
  const port = open();
  const { cells, note, rows } = jobFor(entry.jobs, wide * message.count);
  entry.jobs.push({ step, message, cells, note, rows });
  Object.assign(entry, { next: step + 1, used: ++sent });
  worlds.delete(world);
  worlds.set(world, entry);
  port.postMessage({ world, cells, note, rows, ...message });
  const [[oldest, { used = 0 }]] = worlds;
  if (sent - used > unused) drop(oldest);
  return { world, step };
}

export function drop(world: string | null) {
  if (world && worlds.delete(world)) port?.postMessage({ world, drop: true });
}

function post({ world, step }: Pick<State, "world" | "step">, message: Message, whole: () => Pick<Message, "walls" | "bodies">) {
  const entry = world === null ? undefined : worlds.get(world);
  if (world && entry?.next === step) return send(world, entry, step, message);
  const asks = ({ jobs }: Entry, message: Message) => Bun.deepEquals(jobs.find(job => job.step === step)?.message, message);
  if (world && entry && asks(entry, message)) return { world, step };
  const first = { ...message, ...whole() }, begun = worlds.entries().find(([, entry]) => asks(entry, first));
  return begun ? { world: begun[0], step } : send(crypto.randomUUID(), { jobs: [] }, step, first);
}

function collect({ world, step }: Pick<State, "world" | "step">) {
  const job = world === null ? undefined : worlds.get(world)?.jobs.find(job => job.step === step);
  if (!world || !job) return null;
  const { cells, note, rows } = job;
  if (card.wait(cells, 0, 0) === DONE) return rows;
  worlds.delete(world);
  throw card.words(note) || "The simulation stopped";
}

export const unborn: State = Object.freeze({ world: null, step: 0, serial: 0, asked: null, rows: null, named: null, walls: null, bodies: null, push: null, settings: null, frame: null });
const hold = points({ body: vector(wide), id: number() }), ways = points({ motion: vector(5) }), amounts = ["floor", "bounce", "friction"] as const;

function posed({ asked, count }: Gathered, from: Int32Array | null, last: Last | null, serial: number) {
  const { start } = bodiesOf(asked), body = new Float32Array(wide * count), id = new Float64Array(count);
  for (let i = 0; i < count; i++) {
    const k = from ? from[i] : i;
    if (k < 0 || !last) body.set(start.subarray(7 * i, 7 * i + 7), wide * i), id[i] = serial++;
    else body.set(last.body.subarray(wide * k, wide * k + wide), wide * i), id[i] = last.id[k];
  }
  return { body, id, serial, driven: 0 };
}
const anew = ({ count }: Gathered) => new Int32Array(count).fill(-1), kept = ({ asked, count }: Gathered, { body, id }: Pose) => ({ asked, bodies: fromRecord(hold, { length: count, body, id }) });
export function stood(list: Gathered, serial: number) {
  const now = posed(list, anew(list), null, serial);
  return { ...now, state: { ...unborn, serial: now.serial, ...kept(list, now) } };
}

const listed = <M extends object>({ asked, forms }: Gathered, more: M) => {
  const { stretch, form } = bodiesOf(asked);
  return { stretch: Float32Array.from(stretch), form: Int32Array.from(form), known: [...forms.values()], ...more };
};
export const alike = (a: Asked | null, b: Asked) => a === b || !!a && a.length === b.length && ["start", "stretch", "form"].every(name => {
  const [one, two] = [a, b].map(table => numbersOf(table, name));
  return one.every((n, i) => n === two[i]);
});

function felt({ push }: State, last: Last | null, from: Int32Array | null, count: number) {
  if (!push || !last) return null;
  const motion = numbersOf(push, "motion"), ways = new Float32Array(3 * count);
  for (let i = 0; i < count; i++) {
    const k = from ? from[i] : i;
    if (k >= 0) for (let n = 0; n < 3; n++) ways[3 * i + n] = motion[5 * k + n] - last.body[wide * k + 7 + n];
  }
  return ways;
}
function pushing(body: Float32Array, forces: readonly Pushing[], count: number) {
  if (!forces.length) return null;
  const position = new Float32Array(3 * count), motion = new Float32Array(5 * count);
  for (let i = 0; i < count; i++) {
    position.set(body.subarray(wide * i, wide * i + 3), 3 * i);
    motion.set(body.subarray(wide * i + 7, wide * i + 10), 5 * i);
  }
  const column = pushed(position, motion, forces, count, 1);
  if (isColumn(column)) column.fetch();
  return fromRecord(ways, { length: count, motion: column });
}

export function advance(state: State, list: Gathered, walls: Gathered, rows: Rows, { forces, seconds, ...settings }: Settings) {
  const { count, asked } = list, from = match(state.asked, asked, state.rows ?? null, rows), last = state.bodies && { body: numbersOf(state.bodies, "body"), id: numbersOf(state.bodies, "id") };
  const now = posed(list, from, last, state.serial), { body, serial } = now, said = [...settings.gravity, ...amounts.map(name => settings[name])];
  if (!count) return { ...now, state: { ...unborn, serial } };
  const fresh = from && reformed(state.asked, asked, from), settled = !from || from.length === state.asked?.length && from.every((k, i) => k === i) && !fresh?.includes(1);
  const around = () => listed(walls, { start: Float32Array.from(bodiesOf(walls.asked).start) }), all = (from: Int32Array, fresh: Uint8Array | null) => listed(list, { from, fresh, states: body });
  const posted = last && seconds > 0 ? post({ world: state.world, step: state.step + 1 }, {
    count, seconds, ...settings, wake: !!state.settings && said.some((n, i) => n !== state.settings?.[i]), ways: felt(state, last, from, count),
    walls: alike(state.walls, walls.asked) ? null : around(), bodies: settled ? null : all(from, fresh),
  }, () => ({ walls: around(), bodies: all(anew(list), null) })) : { world: null, step: 0 };
  if (posted.world) body.set(collect(posted)!);
  return { ...now, driven: driven(state.asked, asked, from), state: { ...posted, ...kept(list, now), serial, walls: walls.asked, push: pushing(body, forces, count), settings: said } };
}
