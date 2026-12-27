import { number, points, vector, type Bounds, type Points, type ValueOf } from "@gemma/core";
import { atMost } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { computeColumns, fromRecord, isColumn, type Column } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { dressed, onlyDots, tableOf, told, toldOf, type Table3D } from "./dots.ts";
import { numbersOf } from "./moved.ts";
import { namesOf, paired } from "./names.ts";
import { bindings, each, group, settings, threeOf } from "./on-card.ts";
import { seatsOf, usable, withoutGaps, type Places } from "./places.ts";
import { around } from "./surface.ts";
import { linksShape, type Lines } from "./shapes.ts";

type Rows = ValueOf<typeof named>;
interface Linked { readonly each: number; readonly length: number; readonly links: Lines["links"] }
interface Since { readonly from: number; readonly box: Bounds }
export interface Tail {
  readonly tick: number; readonly live: number; readonly rows: Rows | null; readonly past: Points | null; readonly looks: Points | null; readonly links: Linked | null; readonly box: readonly Since[] | null;
  readonly each?: number; readonly step?: number; readonly phase?: number; readonly faint?: boolean; readonly widest?: number;
}
const { ceil, log2, max } = Math, most = 500_000, none = new Float32Array(8), wide = 5;
const named = points({ id: number(), died: number() }), older = points({ past: vector(3) }), worn = points({ looks: vector(wide) });
export const bare: Tail = Object.freeze({ tick: 0, live: 0, rows: null, past: null, looks: null, links: null, box: [] });

const aging = `fn ageOf(k: u32) -> f32 { return select(settings.phase + f32(k - 1u) * settings.step, 0.0, k == 0u); }`;

const keeping = `${settings(["count", "live", "each", "step", "phase", "oldEach", "oldRate", "oldPhase", "ticks", "sized", "painted", "none"])}
${bindings(["past", "looks", "rows", "position", "sizes", "paints"], ["next", "nextLooks"])}
${aging}
fn placed(row: u32, k: u32) -> vec3f {
  let at = 3u * (row * u32(settings.oldEach) + k);
  return ${threeOf("past", "at")};
}
fn before(row: u32, age: f32) -> vec3f {
  let at = select(1 + (age - settings.oldPhase) * settings.oldRate, age / settings.oldPhase, age < settings.oldPhase);
  let last = u32(settings.oldEach) - 1u;
  let low = min(u32(at), last);
  return mix(placed(row, low), placed(row, min(low + 1u, last)), fract(at));
}
${each(`  let own = i / u32(settings.each);
  let k = i % u32(settings.each);
  let known = rows[2u * own] >= 0;
  let row = u32(max(0.0, rows[2u * own]));
  let lives = own < u32(settings.live);
  let age = ageOf(k);
  var place = vec3f();
  if (lives) { place = ${threeOf("position", "3u * own")}; } else { place = placed(row, 0u); }
  if (known && age > 0) {
    if (age < settings.ticks) { place = mix(place, placed(row, 0u), age / settings.ticks); } else { place = before(row, age - settings.ticks); }
  }
  for (var n = 0u; n < 3u; n++) { next[3u * i + n] = place[n]; }
  if (k > 0u) { return; }
  for (var n = 0u; n < ${wide}u; n++) {
    var look = 1.0;
    if (!lives) { look = looks[${wide}u * row + n]; }
    else if (n == 0u) { if (settings.sized > 0) { look = sizes[own]; } }
    else if (settings.painted > 0) { look = paints[4u * own + n - 1u]; }
    nextLooks[${wide}u * own + n] = look;
  }`)}`;

const drawing = `${settings(["count", "each", "step", "phase", "span", "a", "b", "c"])}
${bindings(["past", "looks", "rows"], ["position", "scale", "color", "opacity"])}
${aging}
fn placed(at: u32) -> vec3f { return ${threeOf("past", "3u * at")}; }
${each(`  let own = i / u32(settings.each);
  let k = i % u32(settings.each);
  let first = own * u32(settings.each);
  let end = 1u + u32(ceil(max(0.0, settings.span - settings.phase) / settings.step));
  let tip = mix(placed(first + end - 1u), placed(first + end), (settings.span - ageOf(end - 1u)) / (ageOf(end) - ageOf(end - 1u)));
  let place = select(placed(i), tip, k >= end);
  for (var n = 0u; n < 3u; n++) {
    position[3u * i + n] = place[n];
    color[4u * i + n] = looks[${wide}u * own + 1u + n];
  }
  color[4u * i + 3u] = 1.0;
  opacity[i] = looks[${wide}u * own + 4u];
  scale[i] = looks[${wide}u * own] * saturate(1 - max(ageOf(k), rows[2u * own + 1u]) / settings.span);`)}`;

const linking = `${settings(["count", "each", "a", "b"])}
${bindings([], ["one", "two"])}
${each(`  let start = i + i / (u32(settings.each) - 1u);
  one[i] = f32(start);
  two[i] = f32(start + 1u);`)}`;
function linksFor(old: Linked | null, count: number, each: number): Linked {
  const room = 2 ** ceil(log2(count)), length = room * (each - 1);
  if (old?.length === length && old.each === each) return old;
  const { one, two } = computeColumns({ code: linking, groups: ceil(length / group), numbers: Float32Array.of(length, each, 0, 0), tables: [], columns: { one: length, two: length } });
  return { each, length, links: fromRecord(linksShape, { length, from: one, to: two }) };
}

function follow({ rows, live, tick: last }: Tail, ids: ArrayLike<number>, tick: number, span: number) {
  const [old, lost]: readonly ArrayLike<number>[] = rows ? ["id", "died"].map(name => numbersOf(rows, name)) : [[], []], room = ids.length + old.length;
  const id = new Float64Array(room), died = new Float64Array(room).fill(tick), ways = new Float32Array(2 * room), { from, gone } = paired(ids, old, live);
  id.set(ids);
  from.forEach((row, i) => { ways[2 * i] = row; });
  let count = ids.length;
  const keep = (row: number, at: number) => {
    if (tick - at >= span || count === most) return;
    id[count] = old[row], died[count] = at, ways[2 * count] = row, ways[2 * count + 1] = tick - at;
    count++;
  };
  for (let row = live; row < old.length; row++) keep(row, lost[row]);
  for (const row of gone) keep(row, last);
  return { count, rows: ways.slice(0, 2 * count), names: fromRecord(named, { length: count, id: id.subarray(0, count), died: died.subarray(0, count) }) };
}

function layout(count: number, span: number, period: number) {
  const each = [128, 64, 32, 16, 8, 4].find(each => count * each <= (each > 32 ? 640_000 : 2_000_000)) ?? 4, step = period * 2 ** max(0, ceil(log2(span / (period * (each - 2)))));
  return { each: ceil(span / step) + 2, step };
}

function boxesOf(old: readonly Since[] | null, table: Table3D, tick: number, span: number) {
  if (isColumn(table.position) && !toldOf(table.position)?.box) return null;
  const kept = old?.filter(({ from }) => tick - from < span) ?? [], box = table.count ? table.box : null;
  return box ? [...kept, { from: tick, box }] : kept;
}

export function trailed(elements: Places, state: Tail, { span, width, time: tick, period }: { readonly span: number; readonly width: number; readonly time: number; readonly period: number }): { readonly state: Tail; readonly lines: Lines } {
  foresee(() => [keeping, drawing, linking]);
  const all = withoutGaps(elements), given = usable(onlyDots(all)), { length: live } = given;
  atMost(live, most, "points");
  const table = tableOf(given), ticks = tick - state.tick, { count, rows, names } = follow(state, namesOf(all, seatsOf(elements)), tick, span);
  if (!count) return { state: { ...bare, tick }, lines: { points: dressed(), links: fromRecord(linksShape, { length: 0, from: [], to: [] }), width } };
  const { each, step } = layout(count, span, period), phase = tick % step < 1e-9 ? step : tick % step, { past, looks } = state, length = each * count, groups = ceil(length / group);
  const kept = computeColumns({
    code: keeping, groups, numbers: Float32Array.of(length, live, each, step, phase, state.each ?? 1, 1 / (state.step ?? 1), state.phase ?? 1, ticks, table.sizes ? 1 : 0, table.paints ? 1 : 0, 0),
    tables: [past ? columnOf(past, "past") as Column : none, looks ? columnOf(looks, "looks") as Column : none, rows, live ? table.position : none, table.sizes ?? none, table.paints ?? none],
    columns: { next: 3 * length, nextLooks: wide * count },
  });
  const drawn = computeColumns({
    code: drawing, groups, numbers: Float32Array.of(length, each, step, phase, span, 0, 0, 0), tables: [kept.next, kept.nextLooks, rows],
    columns: { position: 3 * length, scale: length, color: 4 * length, opacity: length },
  });
  const box = boxesOf(state.box, table, tick, span), faint = table.faint || !!state.faint && count > live, widest = max(live ? table.widest : 0, count > live ? state.widest ?? 0 : 0);
  told(drawn.position, { box: around(box?.map(({ box }) => box) ?? []) });
  told(drawn.scale, { least: 0, widest });
  told(drawn.opacity, { faint, clear: false });
  const links = linksFor(state.links, count, each);
  return {
    state: {
      tick, live, each, step, phase, faint, widest, links, box, rows: names,
      past: fromRecord(older, { length, past: kept.next }), looks: fromRecord(worn, { length: count, looks: kept.nextLooks }),
    },
    lines: { points: dressed(drawn, length), links: links.links, width },
  };
}
