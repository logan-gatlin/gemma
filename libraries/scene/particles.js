import { array, createPoints, input, instruments, literal, number, optional, plural, points, role, transforms, ui, union, vector } from "@gemma/core";
import { columnOf } from "@gemma/graphics/pass.js";
import { lookAround, solidScreen } from "./copies-screen.js";
import { numbersOf } from "./moved.js";
import { angles, home, orbit } from "./orbit.js";
import { placesOf, spot, spots, whole } from "./places.js";
import { frameOf, height, portrait, width } from "./portrait.js";
import { boxFrom, moved, program, pushed, reached } from "./pushes.js";
import { reading } from "./rows.js";
import { forceShape } from "./shapes.js";

const { cos, exp, floor, hypot, imul, max, min, PI, sin, sqrt } = Math;
const wide = 254, most = 1_000_000;
const looks = { rotation: [0, 0, 0], scale: [1, 1, 1], color: [0, 0, 0, 0], opacity: [1] };
const origin = placesOf([[0, 0, 0]]);

function luck(id, k, seed) {
  let n = imul(id + 1, 0x9e3779b1) ^ imul(floor(id / 2 ** 32) + k + 11, 0x85ebca6b) ^ imul(seed + 3, 0xc2b2ae35);
  n = imul(n ^ n >>> 15, 0x2c1b3c6d);
  n = imul(n ^ n >>> 12, 0x297a2d39);
  return ((n ^ n >>> 15) >>> 0) / 2 ** 32;
}

function aim(velocity) {
  const speed = hypot(...velocity), [a, b, c] = speed ? velocity.map(n => n / speed) : [0, 1, 0];
  const [x, y, z] = Math.abs(b) < 0.9 ? [-c, 0, a] : [0, c, -b], long = hypot(x, y, z), side = [x / long, y / long, z / long];
  return { speed, way: [a, b, c], side, up: [b * side[2] - c * side[1], c * side[0] - a * side[2], a * side[1] - b * side[0]] };
}

function births({ places, rate, duration, velocity, spread, variation, seed }, { serial, owed, time }, room) {
  const count = min(floor(owed), room), rows = [], at = [], own = { id: [], born: [], duration: [] };
  const position = numbersOf(places, "position"), rotation = numbersOf(places, "rotation"), axes = new Float64Array(9);
  const { speed, way, side, up } = aim(velocity), least = cos(max(0, min(180, spread)) * PI / 180), varied = max(0, min(1, variation));
  for (let i = 0; i < count; i++) {
    const id = serial + i, chance = k => luck(id, k, seed), age = (owed - i - 1) / rate, span = duration * (1 - varied * chance(4));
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
  return { count, at, own, rows: Float32Array.from(rows) };
}

function without(data, width, gone, count) {
  const kept = new Float64Array(width * count);
  for (let from = 0, to = 0, k = 0; from < data.length; from += width) {
    if (from === width * gone[k]) k++;
    else for (let n = 0; n < width; n++) kept[to++] = data[from + n];
  }
  return kept;
}

const start = Object.freeze({ living: null, reach: null, frame: null, step: 0, time: 0, serial: 0, owed: 0 });
const types = { position: whole.position, id: number() }, inner = { motion: vector(5), born: number(), duration: number() };
for (const name in looks) types[name] = whole[name];
const pick = (columns, names) => Object.fromEntries(names.filter(name => columns[name]).map(name => [name, columns[name]]));

let spare = Array(4).fill(new Float64Array(0));
function aged({ living, time }, room) {
  const { length } = living ?? [], [id, born, duration] = ["id", "born", "duration"].map(name => living && numbersOf(living, name));
  if (spare[0].length < length + room) spare = spare.map(() => new Float64Array(2 * (length + room)));
  const [ids, starts, spans, age] = spare, gone = [];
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

function looksOf(living, gone, at, places, count) {
  const kept = count - at.length, columns = {};
  for (const name in looks) {
    const none = looks[name], width = none.length, known = kept > 0 && living.columns[name];
    const from = at.length ? numbersOf(places, name) : null, seen = at.some(i => none.some((n, k) => from[width * i + k] !== n));
    if (known && !gone.length && !at.length) columns[name] = known;
    if (columns[name] || !known && !seen) continue;
    const data = known ? without(numbersOf(living, name), width, gone, count) : new Float64Array(width * count);
    if (!known) for (let i = 0; i < width * kept; i++) data[i] = none[i % width];
    at.forEach((i, k) => none.forEach((_, n) => { data[width * (kept + k) + n] = from[width * i + n]; }));
    columns[name] = data;
  }
  return columns;
}

const calmed = (box, last, seconds) => !last ? box : box.map(([low, high], k) => {
  const [least, highest] = last[k], share = 1 - exp(-seconds);
  return [min(low, least + (low - least) * share), max(high, highest + (high - highest) * share)];
});

function advance({ living, reach, frame, step, ...old }, { places, forces, ...inputs }, seconds) {
  const time = old.time + seconds, able = places?.length && Object.values(inputs).every(value => value !== null);
  const owed = able ? old.owed + max(0, inputs.rate) * seconds : old.owed, { gone, age, own, kept } = aged({ living, time }, min(floor(owed), most));
  const fresh = able ? births({ places, ...inputs }, { serial: old.serial, time, owed }, most - kept) : { count: 0, at: [], rows: [] };
  for (const name in fresh.own) own[name].set(fresh.own[name], kept);
  for (let i = 0; i < fresh.at.length; i++) age[kept + i] = fresh.rows[8 * i + 6];
  const count = kept + fresh.at.length, now = { time, serial: old.serial + fresh.count, owed: owed % 1, step: seconds };
  if (!count) return { state: { ...now, living: null, reach: null, frame: null }, places: createPoints(types, Object.fromEntries(Object.keys(types).map(name => [name, []])), 0), age: [] };
  const { position, motion } = moved(living && { position: columnOf(living, "position"), motion: columnOf(living, "motion") }, gone, fresh.rows, count, seconds);
  const pushes = pushed(position, motion, forces, count, seconds), next = reached(position, pushes, count, seconds);
  const box = !living || step === seconds ? boxFrom(living ? numbersOf(reach, "reach") : [], fresh.rows) : undefined;
  const columns = { position, motion: pushes, ...looksOf(living, gone, fresh.at, places, count) };
  for (const name in own) columns[name] = own[name].subarray(0, count);
  const all = createPoints(pick({ ...types, ...inner }, Object.keys(columns)), columns, count), names = Object.keys(types);
  return {
    state: { ...now, living: all, reach: createPoints({ reach: vector(6) }, { reach: next }), frame: box ? calmed(box, frame, seconds) : frame },
    places: createPoints(pick(all.points, names), pick(all.columns, names), count, { box }), age: age.subarray(0, count),
  };
}

const flow = ["rate", "duration", "velocity", "spread", "variation", "seed"], sparse = 300;
function cloud(context, view) {
  const inputs = Object.fromEntries(flow.map(key => [key, instruments.sample(context, key)]));
  if (flow.some(key => inputs[key] === null)) return null;
  const duration = max(0, inputs.duration), rate = min(max(0, inputs.rate), sparse / duration);
  const { rows } = births({ places: origin, ...inputs, duration, rate }, { serial: 0, owed: rate * duration, time: 0 }, sparse);
  if (!rows.length) return null;
  const dots = Array.from({ length: rows.length / 8 }, (_, i) => rows.subarray(8 * i, 8 * i + 3));
  return { view, dots, ...frameOf(boxFrom([], rows), orbit(view)) };
}

const titleOf = ({ source }) => program(source).title ?? "Force";
const listOf = value => (Array.isArray(value) ? value : [value]).filter(Boolean);

export default {
  name: "Particles",
  description: "Send out dots that live for a while and are pushed by forces",
  tags: ["emitter", "pop", "particle system", "trapcode particular", "cc particle world", "dust", "sparks", "smoke", "snow", "fire", "simulation", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="currentColor">
    <circle cx="9" cy="14.5" r="2"/><circle cx="5.5" cy="9.5" r="1.5"/><circle cx="11.8" cy="8.8" r="1.5"/><circle cx="3.2" cy="5" r="1.1"/>
    <circle cx="8.3" cy="4.6" r="1.1"/><circle cx="14.6" cy="4.2" r="1.1"/><circle cx="6" cy="1.8" r=".7"/><circle cx="12" cy="1.6" r=".7"/>
  </svg>`,
  stateful: true,
  pixels: [],
  config: { view: home },
  validate: { view: angles },
  inputs: {
    places: role("optional", union(spots, array(spot))), forces: role("optional", union(forceShape, array(union(forceShape, literal(null))))),
    rate: input(number(), 100), duration: input(number(), 2), velocity: input(vector(3), [0, 2, 0]),
    spread: input(number(), 20), variation: input(number(), 0.3), seed: input(number(), 0),
  },
  outputs: { places: points({ ...types, ...Object.fromEntries(Object.keys(looks).map(name => [name, optional(types[name])])) }, "place"), age: array(number()) },
  execute({ inputs: { places: given, forces, ...inputs }, config: { view }, connected, previous, saveState, delta, report }) {
    const from = given ? placesOf(given) : connected.includes("places") ? null : origin;
    const next = advance(previous?.state ?? start, { places: from, forces: listOf(forces), ...inputs }, delta), { places, age } = next, count = age.length;
    saveState(next.state);
    report(() => ({
      ...(count && portrait([places], view, next.state.frame && { box: next.state.frame })), count, begun: next.state.time > 0,
      ...(count === most && { fault: `At most ${most.toLocaleString("en")} particles at once` }),
    }));
    return { places, age };
  },
  actions: { look: lookAround },
  display(context) {
    const { config: { view }, ports: { places, forces }, report, error } = context, list = listOf(forces.value ?? []);
    const preview = !places.connected && !report?.begun, shown = preview ? cloud(context, view) : report;
    const told = (key, text, live) => ui.ports(reading(text, live, wide), { input: key });
    return [ui.row([
      ui.column([
        told("places", places.value ? plural(places.value.length, "place") : "—", !!places.value),
        told("forces", list.map(titleOf).join(" · ") || "—", list.length > 0),
        ui.number("rate", { min: 0, unit: "/s", step: 1 }),
        ui.number("duration", { format: "duration", min: 0 }),
        ui.vector("velocity", ["X", "Y", "Z"], { step: 0.01 }),
        ui.number("spread", { min: 0, unit: "°", span: [0, 180], max: 180, step: 1 }),
        ui.number("variation", { min: 0, format: "percentage", span: [0, 1], max: 1 }),
        ui.number("seed", { format: "integer" }),
      ]),
      ui.column([
        instruments.mount(solidScreen(shown, { preview, error }), {}, { places: height / 2 - 40, age: height / 2 + 40 }),
        reading(report ? plural(report.count, "particle") : "—", !!report?.count, width),
      ], { gap: "tight" }),
    ], { gap: "section", align: "start" })];
  },
};
