import { createPoints, number, vector } from "@gemma/core";
import { columnOf } from "@gemma/graphics/pass.js";
import { bodiesOf, driven, match, reformed, wide } from "./bodies.js";
import { numbersOf } from "./moved.js";
import { pushed } from "./pushes.js";

const { card } = globalThis[Symbol.for("gemma.media")], connect = globalThis[Symbol.for("gemma.connect")];
const [DONE, LOST] = [1, 2], recent = 4, unused = 1000;
const worlds = new Map();
let port, sent = 0;

export function open() {
  if (port) return;
  const own = port = connect(new URL("./bodies-worker.js", import.meta.url));
  own.unref?.();
  own.addEventListener("close", () => {
    if (port === own) port = undefined;
    for (const { jobs } of worlds.values()) for (const { cells } of jobs) if (!Atomics.compareExchange(cells, 0, 0, LOST)) Atomics.notify(cells, 0);
    worlds.clear();
  });
}

function jobFor(jobs, size) {
  const old = jobs.length === recent ? jobs.shift() : null;
  if (old?.rows.length === size) return { ...old, cells: old.cells.fill(0) };
  const shared = new SharedArrayBuffer(4112 + 4 * size);
  return { cells: new Int32Array(shared, 0, 4), note: new Uint8Array(shared, 16, 4096), rows: new Float32Array(shared, 4112) };
}

function send(world, entry, step, message) {
  open();
  const { cells, note, rows } = jobFor(entry.jobs, wide * message.count);
  entry.jobs.push({ step, message, cells, note, rows });
  Object.assign(entry, { next: step + 1, used: ++sent });
  worlds.delete(world);
  worlds.set(world, entry);
  port.postMessage({ world, cells, note, rows, ...message });
  const [oldest, { used }] = worlds.entries().next().value;
  if (sent - used > unused) drop(oldest);
  return { world, step };
}

export function drop(world) {
  if (worlds.delete(world)) port.postMessage({ world, drop: true });
}

function post({ world, step }, message, whole) {
  const entry = worlds.get(world);
  if (entry?.next === step) return send(world, entry, step, message);
  if (entry && Bun.deepEquals(entry.jobs.find(job => job.step === step)?.message, message)) return { world, step };
  return send(crypto.randomUUID(), { jobs: [] }, step, { ...message, ...whole() });
}

function collect({ world, step }) {
  const { cells, note, rows } = worlds.get(world)?.jobs.find(job => job.step === step) ?? {};
  if (!cells) return null;
  if (card.wait(cells, 0, 0) === DONE) return rows;
  worlds.delete(world);
  throw card.words(note) || "The simulation stopped";
}

export const unborn = Object.freeze({ world: null, step: 0, serial: 0, asked: null, rows: null, named: null, walls: null, bodies: null, push: null, settings: null, frame: null });
const hold = { body: vector(wide), id: number() }, amounts = ["floor", "bounce", "friction"];

function posed({ asked, count }, from, last, serial) {
  const { start } = bodiesOf(asked), body = new Float32Array(wide * count), id = new Float64Array(count);
  for (let i = 0; i < count; i++) {
    const k = from ? from[i] : i;
    if (k < 0) body.set(start.subarray(7 * i, 7 * i + 7), wide * i), id[i] = serial++;
    else body.set(last.body.subarray(wide * k, wide * k + wide), wide * i), id[i] = last.id[k];
  }
  return { body, id, serial, driven: 0 };
}
const anew = ({ count }) => new Int32Array(count).fill(-1), kept = ({ asked, count }, { body, id }) => ({ asked, bodies: createPoints(hold, { body, id }, count) });
export function stood(list, serial) {
  const now = posed(list, anew(list), null, serial);
  return { ...now, state: { ...unborn, serial: now.serial, ...kept(list, now) } };
}

const listed = ({ asked, forms }, more) => {
  const { stretch, form } = bodiesOf(asked);
  return { stretch: Float32Array.from(stretch), form: Int32Array.from(form), known: [...forms.values()], ...more };
};
export const alike = (a, b) => a === b || a?.length === b.length && ["start", "stretch", "form"].every(name => {
  const [one, two] = [a, b].map(table => columnOf(table, name));
  return one.every((n, i) => n === two[i]);
});

function felt({ push }, last, from, count) {
  if (!push) return null;
  const motion = numbersOf(push, "motion"), ways = new Float32Array(3 * count);
  for (let i = 0; i < count; i++) {
    const k = from ? from[i] : i;
    if (k >= 0) for (let n = 0; n < 3; n++) ways[3 * i + n] = motion[5 * k + n] - last.body[wide * k + 7 + n];
  }
  return ways;
}
function pushing(body, forces, count) {
  if (!forces.length) return null;
  const position = new Float32Array(3 * count), motion = new Float32Array(5 * count);
  for (let i = 0; i < count; i++) {
    position.set(body.subarray(wide * i, wide * i + 3), 3 * i);
    motion.set(body.subarray(wide * i + 7, wide * i + 10), 5 * i);
  }
  const column = pushed(position, motion, forces, count, 1);
  column.fetch();
  return createPoints({ motion: vector(5) }, { motion: column });
}

export function advance(state, list, walls, rows, { forces, seconds, ...settings }) {
  const { count, asked } = list, from = match(state.asked, asked, state.rows, rows), last = state.bodies && { body: collect(state) ?? columnOf(state.bodies, "body"), id: columnOf(state.bodies, "id") };
  const now = posed(list, from, last, state.serial), { body, serial } = now, said = [...settings.gravity, ...amounts.map(name => settings[name])];
  if (!count) return { ...now, state: { ...unborn, serial } };
  const fresh = from && reformed(state.asked, asked, from), settled = !from || from.length === state.asked?.length && from.every((k, i) => k === i) && !fresh.includes(1);
  const around = () => listed(walls, { start: Float32Array.from(bodiesOf(walls.asked).start) }), all = (from, fresh) => listed(list, { from, fresh, states: body });
  const posted = post({ world: state.world, step: state.step + 1 }, {
    count, seconds, ...settings, wake: !!state.settings && said.some((n, i) => n !== state.settings[i]), ways: felt(state, last, from, count),
    walls: alike(state.walls, walls.asked) ? null : around(), bodies: settled ? null : all(from, fresh),
  }, () => ({ walls: around(), bodies: all(anew(list), null) }));
  return { ...now, driven: driven(state.asked, asked, from), state: { ...posted, ...kept(list, now), serial, walls: walls.asked, push: pushing(body, forces, count), settings: said } };
}
