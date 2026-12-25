import { createPoints, number, vector } from "@gemma/core";
import { columnOf, computeColumns } from "@gemma/graphics/pass.js";
import { onlyDots, tableOf, told } from "./dots.js";
import { numbersOf } from "./moved.js";
import { bindings } from "./on-card.js";
import { faultOf, placesOf } from "./places.js";

const { ceil, log2, max, min } = Math, group = 256, most = 500_000, none = new Float32Array(8), wide = 5;
const copy = { position: vector(3), scale: number(), color: vector(4), opacity: number() };
export const bare = Object.freeze({ tick: 0, live: 0, rows: null, past: null, looks: null, links: null, box: [] });

const settings = names => `struct Settings { ${names.map(name => `${name}: f32`).join(", ")} }
@group(0) @binding(0) var<uniform> settings: Settings;`;
const start = `@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.count)) { return; }`;
const aging = `fn ageOf(k: u32) -> f32 { return select(settings.phase + f32(k - 1u) * settings.step, 0.0, k == 0u); }`;
const triple = (name, at) => `vec3f(${name}[${at}], ${name}[${at} + 1u], ${name}[${at} + 2u])`;

const keeping = `${settings(["count", "live", "each", "step", "phase", "oldEach", "oldRate", "oldPhase", "ticks", "sized", "painted", "none"])}
${bindings(["past", "looks", "rows", "position", "sizes", "paints"], ["next", "nextLooks"])}
${aging}
fn placed(row: u32, k: u32) -> vec3f {
  let at = 3u * (row * u32(settings.oldEach) + k);
  return ${triple("past", "at")};
}
fn before(row: u32, age: f32) -> vec3f {
  let at = select(1 + (age - settings.oldPhase) * settings.oldRate, age / settings.oldPhase, age < settings.oldPhase);
  let last = u32(settings.oldEach) - 1u;
  let low = min(u32(at), last);
  return mix(placed(row, low), placed(row, min(low + 1u, last)), fract(at));
}
${start}
  let known = rows[2u * i] >= 0;
  let row = u32(max(0.0, rows[2u * i]));
  let lives = i < u32(settings.live);
  var head = vec3f();
  if (lives) { head = ${triple("position", "3u * i")}; } else { head = placed(row, 0u); }
  for (var k = 0u; k < u32(settings.each); k++) {
    let age = ageOf(k);
    var place = head;
    if (known && age > 0) {
      if (age < settings.ticks) { place = mix(head, placed(row, 0u), age / settings.ticks); } else { place = before(row, age - settings.ticks); }
    }
    let at = 3u * (i * u32(settings.each) + k);
    for (var n = 0u; n < 3u; n++) { next[at + n] = place[n]; }
  }
  for (var n = 0u; n < ${wide}u; n++) {
    var look = 1.0;
    if (!lives) { look = looks[${wide}u * row + n]; }
    else if (n == 0u) { if (settings.sized > 0) { look = sizes[i]; } }
    else if (settings.painted > 0) { look = paints[4u * i + n - 1u]; }
    nextLooks[${wide}u * i + n] = look;
  }
}`;

const drawing = `${settings(["count", "each", "step", "phase", "span", "a", "b", "c"])}
${bindings(["past", "looks", "rows"], ["position", "scale", "color", "opacity"])}
${aging}
fn placed(at: u32) -> vec3f { return ${triple("past", "3u * at")}; }
${start}
  let first = i * u32(settings.each);
  let end = 1u + u32(ceil(max(0.0, settings.span - settings.phase) / settings.step));
  let tip = mix(placed(first + end - 1u), placed(first + end), (settings.span - ageOf(end - 1u)) / (ageOf(end) - ageOf(end - 1u)));
  for (var k = 0u; k < u32(settings.each); k++) {
    let at = first + k;
    let place = select(placed(at), tip, k >= end);
    for (var n = 0u; n < 3u; n++) {
      position[3u * at + n] = place[n];
      color[4u * at + n] = looks[${wide}u * i + 1u + n];
    }
    color[4u * at + 3u] = 1.0;
    opacity[at] = looks[${wide}u * i + 4u];
    scale[at] = looks[${wide}u * i] * saturate(1 - max(ageOf(k), rows[2u * i + 1u]) / settings.span);
  }
}`;

const linking = `${settings(["count", "each", "a", "b"])}
${bindings([], ["one", "two"])}
${start}
  for (var k = 0u; k + 1u < u32(settings.each); k++) {
    let at = i * (u32(settings.each) - 1u) + k;
    one[at] = f32(i * u32(settings.each) + k);
    two[at] = f32(i * u32(settings.each) + k + 1u);
  }
}`;
function linksFor(old, count, each) {
  const room = 2 ** ceil(log2(count)), length = room * (each - 1);
  if (old?.length === length && old.each === each) return old;
  const { one, two } = computeColumns({ code: linking, groups: ceil(room / group), numbers: Float32Array.of(room, each, 0, 0), tables: [], columns: { one: length, two: length } });
  return { each, length, links: createPoints({ from: number(), to: number() }, { from: one, to: two }, length) };
}

function climbs(ids, count = ids.length) {
  for (let i = 1; i < count; i++) if (!(ids[i] > ids[i - 1])) return false;
  return true;
}
function namesOf(places) {
  const own = places.points.id === "number" && numbersOf(places, "id");
  return own && (climbs(own) || new Set(own).size === own.length) ? own : Float64Array.from({ length: places.length }, (_, i) => i);
}

function follow({ rows, live, tick: last }, ids, tick, span) {
  const [old, lost] = rows ? ["id", "died"].map(name => numbersOf(rows, name)) : [[], []], room = ids.length + old.length;
  const id = new Float64Array(room), died = new Float64Array(room).fill(tick), ways = new Float32Array(2 * room), gone = [];
  id.set(ids);
  if (climbs(ids) && climbs(old, live)) {
    let row = 0;
    for (let i = 0; i < ids.length; i++) {
      while (row < live && old[row] < ids[i]) gone.push(row++);
      ways[2 * i] = row < live && old[row] === ids[i] ? row++ : -1;
    }
    while (row < live) gone.push(row++);
  } else {
    const known = new Map();
    for (let row = 0; row < live; row++) known.set(old[row], row);
    ids.forEach((own, i) => {
      ways[2 * i] = known.get(own) ?? -1;
      known.delete(own);
    });
    for (const row of known.values()) gone.push(row);
  }
  let count = ids.length;
  const keep = (row, at) => {
    if (tick - at >= span || count === most) return;
    id[count] = old[row], died[count] = at, ways[2 * count] = row, ways[2 * count + 1] = tick - at;
    count++;
  };
  for (let row = live; row < old.length; row++) keep(row, lost[row]);
  for (const row of gone) keep(row, last);
  return { count, rows: ways.slice(0, 2 * count), names: createPoints({ id: number(), died: number() }, { id: id.subarray(0, count), died: died.subarray(0, count) }, count) };
}

function layout(count, span) {
  const each = [128, 64, 32, 16, 8, 4].find(each => count * each <= (each > 32 ? 640_000 : 2_000_000)), step = 2 ** max(0, ceil(log2(span / (each - 2))));
  return { each: ceil(span / step) + 2, step };
}

const around = boxes => [0, 1, 2].map(k => [min(...boxes.map(box => box[k][0])), max(...boxes.map(box => box[k][1]))]);
function boxesOf(old, given, table, tick, span) {
  if (table.position.desk && !given.box) return null;
  const kept = old?.filter(({ from }) => tick - from < span) ?? [], box = table.count ? table.box : null;
  return box ? [...kept, { from: tick, box }] : kept;
}

export function trailed(elements, state, { span, width, ticks }) {
  const given = Array.isArray(elements) ? placesOf(elements) : onlyDots(elements), { length: live } = given;
  const fault = faultOf(given) ?? (live > most ? `At most ${most.toLocaleString("en")} points` : undefined);
  if (fault) return { fault, state: bare };
  const table = tableOf(given), tick = state.tick + ticks, { count, rows, names } = follow(state, namesOf(elements.points ? elements : given), tick, span);
  if (!count) return { state: { ...bare, tick }, lines: { points: createPoints(copy, { position: [], scale: [], color: [], opacity: [] }, 0), links: createPoints({ from: number(), to: number() }, { from: [], to: [] }, 0), width } };
  const { each, step } = layout(count, span), phase = (tick + step - 1) % step + 1, { past, looks } = state, groups = ceil(count / group);
  const kept = computeColumns({
    code: keeping, groups, numbers: Float32Array.of(count, live, each, step, phase, state.each ?? 1, 1 / (state.step ?? 1), state.phase ?? 1, ticks, table.sizes ? 1 : 0, table.paints ? 1 : 0, 0),
    tables: [past ? columnOf(past, "past") : none, looks ? columnOf(looks, "looks") : none, rows, live ? table.position : none, table.sizes ?? none, table.paints ?? none],
    columns: { next: 3 * each * count, nextLooks: wide * count },
  });
  const drawn = computeColumns({
    code: drawing, groups, numbers: Float32Array.of(count, each, step, phase, span, 0, 0, 0), tables: [kept.next, kept.nextLooks, rows],
    columns: { position: 3 * each * count, scale: each * count, color: 4 * each * count, opacity: each * count },
  });
  const faint = table.faint || !!state.faint && count > live, widest = max(live ? table.widest : 0, count > live ? state.widest ?? 0 : 0);
  told(drawn.scale, { least: 0, widest });
  told(drawn.opacity, { faint, clear: false });
  const links = linksFor(state.links, count, each), box = boxesOf(state.box, given, table, tick, span);
  return {
    state: {
      tick, live, each, step, phase, faint, widest, links, box, rows: names,
      past: createPoints({ past: vector(3) }, { past: kept.next }, each * count), looks: createPoints({ looks: vector(wide) }, { looks: kept.nextLooks }, count),
    },
    lines: { points: createPoints(copy, drawn, each * count, { box: box?.length ? around(box.map(({ box }) => box)) : undefined }), links: links.links, width },
  };
}
