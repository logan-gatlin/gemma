import { array, atMost, clamp, filled, input, instruments, keysOf, literal, node, number, optional, output, plural, points, transforms, ui, union, variadic, vector, type Bounds, type Fields, type Kind, type Numbers, type Points, type Table, type Vector2, type Vector3 } from "@gemma/core";
import { columnOf, createPoints, type Column } from "@gemma/graphics/pass.ts";
import { luck } from "./chance.ts";
import { solidScreen } from "./copies-screen.ts";
import { numbersOf } from "./moved.ts";
import { angles, home, lookAround, orbit } from "./orbit.ts";
import { forceRows } from "./panels.ts";
import { placesOf, spotsShape, whole, withoutGaps, type Listed } from "./places.ts";
import { calmed, frameOf, height, portrait } from "./portrait.ts";
import { boxFrom, moved, pushed, reached } from "./pushes.ts";
import { forceShape, type Force } from "./shapes.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Data = ArrayLike<number>;
type Cloud = Points<Fields<typeof spots>>;
interface Flow { readonly rate: number; readonly duration: number; readonly velocity: Vector3; readonly spread: number; readonly variation: number; readonly seed: number }
type Given = { readonly [K in keyof Flow]: Flow[K] | null };
interface Fresh { readonly at: readonly number[]; readonly own: Readonly<Record<"id" | "born" | "duration", readonly number[]>>; readonly rows: Float32Array }
interface State { readonly living: Listed | null; readonly reach: Points | null; readonly frame: Bounds | null; readonly step: number; readonly time: number; readonly serial: number; readonly owed: number }
const { cos, floor, hypot, max, min, PI, sin, sqrt } = Math;
const wide = 254, most = 1_000_000;
const looks = { rotation: [0, 0, 0], scale: [1, 1, 1], color: [0, 0, 0, 0], opacity: [1] }, { position: placed, ...dress } = whole;
const spots = { position: placed, id: number(), rotation: optional(dress.rotation), scale: optional(dress.scale), color: optional(dress.color), opacity: optional(dress.opacity) };
const origin = placesOf([[0, 0, 0]]);

function aim(velocity: Vector3) {
  const speed = hypot(...velocity), [a, b, c]: Vector3 = speed ? three(k => velocity[k] / speed) : [0, 1, 0];
  const [x, y, z] = Math.abs(b) < 0.9 ? [-c, 0, a] : [0, c, -b], long = hypot(x, y, z), side = [x / long, y / long, z / long];
  return { speed, way: [a, b, c], side, up: [b * side[2] - c * side[1], c * side[0] - a * side[2], a * side[1] - b * side[0]] };
}

function births({ places, rate, duration, velocity, spread, variation, seed }: Flow & { readonly places: Listed }, { serial, owed, time, first = 0 }: { readonly serial: number; readonly owed: number; readonly time: number; readonly first?: number }): Fresh {
  const rows: number[] = [], at: number[] = [], own: Record<"id" | "born" | "duration", number[]> = { id: [], born: [], duration: [] };
  const position = numbersOf(places, "position"), rotation = numbersOf(places, "rotation"), axes = new Float64Array(9);
  const { speed, way, side, up } = aim(velocity), least = cos(max(0, min(180, spread)) * PI / 180), varied = clamp(variation);
  for (let i = first; i < floor(owed); i++) {
    const id = serial + i, chance = (k: number) => luck(id, k, seed), age = (owed - i - 1) / rate, span = duration * (1 - varied * chance(4));
    if (!(age < span)) continue;
    const from = floor(chance(0) * places.length), c = 1 - chance(1) * (1 - least), s = sqrt(max(0, 1 - c * c)), turn = 2 * PI * chance(2), fast = speed * (1 - varied * chance(3));
    const [x, y, z] = way.map((n, k) => fast * (n * c + (side[k] * cos(turn) + up[k] * sin(turn)) * s));
    transforms.axes(rotation[3 * from], rotation[3 * from + 1], rotation[3 * from + 2], axes);
    const go = [0, 1, 2].map(k => axes[k] * x + axes[3 + k] * y + axes[6 + k] * z);
    rows.push(...go.map((n, k) => position[3 * from + k] + n * age), ...go, age / span, 1 / span);
    at.push(from);
    own.id.push(id);
    own.born.push(time - age);
    own.duration.push(span);
  }
  return { at, own, rows: Float32Array.from(rows) };
}

function without(data: Data, width: number, gone: readonly number[], count: number) {
  const kept = new Float64Array(width * count);
  for (let from = 0, to = 0, k = 0; from < data.length; from += width) {
    if (from === width * gone[k]) k++;
    else for (let n = 0; n < width; n++) kept[to++] = data[from + n];
  }
  return kept;
}

const start: State = Object.freeze({ living: null, reach: null, frame: null, step: 0, time: 0, serial: 0, owed: 0 });
const types = { position: placed, id: number(), ...dress }, inner = { motion: vector(5), born: number(), duration: number() }, nobody: Fresh = { at: [], own: { id: [], born: [], duration: [] }, rows: new Float32Array(0) };
const pick = <T,>(columns: Table<T>, names: readonly string[]) => Object.fromEntries(names.filter(name => columns[name]).map(name => [name, columns[name]]));

let spare: Float64Array[] = Array(4).fill(new Float64Array(0));
function aged({ living, time }: Pick<State, "living" | "time">, room: number) {
  const { length } = living ?? [], [id, born, duration] = ["id", "born", "duration"].map(name => living ? numbersOf(living, name) : []);
  if (spare[0].length < length + room) spare = spare.map(() => new Float64Array(2 * (length + room)));
  const [ids, starts, spans, age] = spare, gone: number[] = [];
  let kept = 0;
  for (let i = 0; i < length; i++) {
    const share = (time - born[i]) / duration[i];
    if (share < 1) {
      ids[kept] = id[i], starts[kept] = born[i], spans[kept] = duration[i], age[kept] = share;
      kept++;
    } else gone.push(i);
  }
  return { gone, age, kept, own: { id: ids, born: starts, duration: spans } };
}

function looksOf(living: Listed | null, gone: readonly number[], at: readonly number[], places: Listed | null, count: number) {
  const kept = count - at.length, columns: Record<string, object> = {};
  for (const name of keysOf(looks)) {
    const none = looks[name], width = none.length, known = kept > 0 && living ? living.columns[name] : undefined;
    const from = at.length && places ? numbersOf(places, name) : [], seen = at.some(i => none.some((n, k) => from[width * i + k] !== n));
    if (known && !gone.length && !at.length) columns[name] = known;
    if (columns[name] || !known && !seen) continue;
    const data = known && living ? without(numbersOf(living, name), width, gone, count) : new Float64Array(width * count);
    if (!known) for (let i = 0; i < width * kept; i++) data[i] = none[i % width];
    at.forEach((i, k) => none.forEach((_, n) => { data[width * (kept + k) + n] = from[width * i + n]; }));
    columns[name] = data;
  }
  return columns;
}

function advance({ living, reach, frame, step, ...old }: State, { places, forces, ...inputs }: Given & { readonly places: Listed | null; readonly forces: readonly Force[] }, seconds: number) {
  const time = old.time + seconds, flow = places?.length && filled(inputs) ? { places, ...inputs } : null;
  const rate = flow ? max(0, flow.rate) : 0, owed = old.owed + rate * seconds, due = floor(owed);
  const first = max(0, floor(owed - rate * max(0, inputs.duration ?? 0)) - 1), { gone, age, own, kept } = aged({ living, time }, min(due - first, most));
  atMost(kept + due - first, most, "particles");
  const fresh = flow ? births(flow, { serial: old.serial, time, owed, first }) : nobody;
  for (const name of keysOf(own)) own[name].set(fresh.own[name], kept);
  for (let i = 0; i < fresh.at.length; i++) age[kept + i] = fresh.rows[8 * i + 6];
  const count = kept + fresh.at.length, now = { time, serial: old.serial + due, owed: owed % 1, step: seconds };
  if (!count) return { state: { ...now, living: null, reach: null, frame: null }, places: createPoints(types, { position: [], id: [], rotation: [], scale: [], color: [], opacity: [] }, 0) as Cloud, age: [] };
  const { position, motion } = moved(living && { position: columnOf(living, "position") as Column, motion: columnOf(living, "motion") as Column }, gone, fresh.rows, count, seconds);
  const pushes = pushed(position, motion, forces, count, seconds), next = reached(position, pushes, count, seconds);
  const box = !living || step === seconds ? boxFrom(living && reach ? numbersOf(reach, "reach") : [], fresh.rows) : undefined;
  const columns: Record<string, object> = { position, motion: pushes, ...looksOf(living, gone, fresh.at, places, count) };
  for (const name of keysOf(own)) columns[name] = own[name].subarray(0, count);
  const all = createPoints(pick({ ...types, ...inner }, Object.keys(columns)), columns, count), names = Object.keys(types);
  return {
    state: { ...now, living: all, reach: createPoints({ reach: vector(6) }, { reach: next }), frame: box ? calmed(box, frame, seconds) : frame },
    places: createPoints(pick(all.points as Table<Kind>, names), pick(all.columns as Table<object>, names), count, { box }) as unknown as Cloud, age: age.subarray(0, count) as unknown as Numbers,
  };
}

const sparse = 300;
function cloud(inputs: Given, view: Vector2) {
  if (!filled(inputs)) return null;
  const duration = max(0, inputs.duration), rate = min(max(0, inputs.rate), sparse / duration);
  const { rows } = births({ places: origin, ...inputs, duration, rate }, { serial: 0, owed: rate * duration, time: 0 });
  if (!rows.length) return null;
  const dots = Array.from({ length: rows.length / 8 }, (_, i): Vector3 => [rows[8 * i], rows[8 * i + 1], rows[8 * i + 2]]);
  return { view, dots, ...frameOf(boxFrom([], rows), orbit(view)) };
}

export default node({
  name: "Particles",
  description: "Send out dots that live for a while and are pushed by forces",
  tags: ["emitter", "dust", "pop", "particle system", "trapcode particular", "cc particle world", "sparks", "smoke", "simulation", "snow", "confetti", "fire", "3d", "rain"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="currentColor">
    <circle cx="9" cy="14.5" r="2"/><circle cx="5.5" cy="9.5" r="1.5"/><circle cx="11.8" cy="8.8" r="1.5"/><circle cx="3.2" cy="5" r="1.1"/>
    <circle cx="8.3" cy="4.6" r="1.1"/><circle cx="14.6" cy="4.2" r="1.1"/><circle cx="6" cy="1.8" r=".7"/><circle cx="12" cy="1.6" r=".7"/>
  </svg>`,
  remembers: true,
  everyTick: true,
  types: {} as { state: State; report: { readonly frame: Bounds | null; readonly begun: boolean } },
  config: { view: home },
  view: ["view"],
  validate: { view: angles },
  inputs: {
    places: input(spotsShape, null, "Where the particles start.", { role: "optional" }),
    force: variadic(array(union(forceShape, literal(null))), null, "What pushes the particles, from Force.", { role: "optional" }),
    rate: input(number(), 100, "How many start in a second."),
    duration: input(number(), 2, "How long each one lives, in seconds."),
    velocity: input(vector(3), [0, 200, 0], "How fast and which way they start."),
    spread: input(number(), 20, "How far they stray from that direction, in degrees."),
    variation: input(number(), 0.3, "How much they differ in speed and life, from 0 to 1."),
    seed: input(number(), 0, "Each number gives a different random pattern."),
  },
  outputs: {
    places: output(points(spots, "place"), "Where each particle is now."),
    age: output(array(number()), "How much of its life each one has behind it, from 0 to 1."),
  },
  execute({ inputs: { places: given, force, ...inputs }, connected, previous, saveState, delta, report }) {
    const from = given ? placesOf(withoutGaps(given)) : connected.includes("places") ? null : origin;
    const { state, places, age } = advance(previous?.state ?? start, { places: from, forces: force.flat().filter(push => push !== null), ...inputs }, delta);
    saveState(state);
    report({ frame: state.frame, begun: state.time > 0 });
    return { places, age };
  },
  preview: ({ outputs: { places }, config: { view }, report }) => places?.length ? portrait([places], view, report?.frame ? { box: report.frame } : undefined) : null,
  actions: { look: lookAround },
  display(context) {
    const { config: { view }, ports: { places, force }, preview, report, error } = context;
    const veiled = !places.connected && !report?.begun, made = context.outputs.places;
    return [ui.row([
      ui.column([
        ui.ports(ui.readout(places.value && plural(withoutGaps(places.value).length, "place"), { width: wide }), { input: "places" }),
        forceRows(force),
        ui.number("rate", { min: 0, unit: "/s", step: 1 }),
        ui.number("duration", { format: "duration", min: 0 }),
        ui.vector("velocity", ["X", "Y", "Z"], { step: 1 }),
        ui.number("spread", { min: 0, unit: "°", span: [0, 180], max: 180, step: 1 }),
        ui.number("variation", { min: 0, format: "percentage", span: [0, 1], max: 1 }),
        ui.number("seed", { format: "integer" }),
      ]),
      ui.column([
        instruments.mount(solidScreen(veiled ? cloud(instruments.samples(context, ["rate", "duration", "velocity", "spread", "variation", "seed"]), view) : preview, { veiled, error }), {}, { places: height / 2 - 40, age: height / 2 + 40 }),
        ui.readout(made && plural(made.length, "particle")),
      ], { gap: "tight" }),
    ], { gap: "section", align: "start" })];
  },
});
