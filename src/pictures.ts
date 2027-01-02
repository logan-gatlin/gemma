import { contents, isCollection, type Branch } from "./native.ts";
import { light } from "../libraries/core/internal.ts";
import { shrink, spans } from "./shrink.ts";
import type { Format, Kind, Mesh, Picture, Samples, Size, Table, Vector2 } from "../libraries/core/index.ts";
import type { Slot } from "../libraries/graphics/pass-worker.ts";
import type { Place } from "../libraries/graphics/shared.ts";
import type { About, Buffers, Desk, Fail, Far, Flaw, Late, Lists, Media, Passes, Pixel, Pixels, Plan, Probe, Sample, Sheet, Sight, Simulation, Step, Telling, Ticket, Values, View, Watch } from "./types.ts";

type Handle = Picture | Mesh | Far;
type Visit = (handle: Handle) => void;
type Order = "tick" | "preview" | "calm" | "held" | "still" | "export";
type Sim = Pick<Simulation, "plan" | "state">;
type Purpose = "measure" | "draw" | "card";
type Shrunk = Omit<Sight, "handle" | "room">;
interface Item { readonly view?: View | null; readonly ticket?: Ticket; readonly place?: Place; round?: number; rings?: boolean; readonly seen?: Map<string, number> }
interface Spot { handle: Picture; room: string; local: boolean; shown?: View; asked?: Asked }
interface Asked { readonly handle: Picture; readonly room: Vector2; readonly local: boolean }
interface Surroundings {
  readonly probe: Probe;
  forFace<T>(work: () => T): T;
  readonly lists: Lists; readonly buffers: Buffers; readonly about: About; readonly sheet: Sheet; readonly watch: Watch; readonly isLate: Media["isLate"]; readonly isUnmade: Media["isUnmade"]; readonly Retold: Telling["Retold"]; readonly troubleOf: Telling["troubleOf"]; readonly trace: Values["trace"]; readonly fail: Fail;
  readonly drawn: { last: unknown }; wall(): number; goOn(quietly?: boolean): boolean;
}

type Reduce = (work: import("./thumbnail.ts").Work, height: number, most?: number) => Generator<void>;
interface Bell { cells?: Int32Array }

export default (memory: number, reduce?: Reduce) => (api: Surroundings) => {
  "use strict";
  const { lists, buffers, about, sheet, watch, wall, isLate, isUnmade, Retold, troubleOf, trace, goOn, drawn } = api, fail: Fail = api.fail;
  const LEAST = 128, ALONE = 2 ** 18, ROOM: Vector2 = [512, 300], SLACK = 64 * 1024 * 1024, SLICE = 3;
  const [DONE, CROWDED, LOST] = [1, -3, -4];
  const troubles = {
    full: "There is no memory left. Use smaller pictures, shorter lists, or a shorter delay.",
    crowded: "The graphics card has too little free memory for this picture.",
    gone: "The graphics card was reset, so this picture is gone.",
    late: "The graphics card is still at work on this picture.",
  };
  const desks = new Set<Desk>(), places = new Map<Place, { readonly known: Map<string, Item>; readonly key: string; readonly item: Item }>(), scans = new WeakMap<Sample, readonly Handle[]>(), carriers = new WeakMap<Plan, readonly string[]>();
  const views = new WeakMap<object, Map<string, Item>>(), cards = new WeakMap<object, Map<string, Item>>(), blanks = new WeakMap<object, Map<string | null, { readonly handle: Picture; readonly note: string | null }>>();
  const turned = new WeakMap<object, Map<Format, Pixels>>(), rows = new Map<string, Map<string, Spot>>();
  const formats: Readonly<Record<Format, { readonly channels: number; readonly Type: Pixel; readonly most: number }>> = {
    rgba8: { channels: 4, Type: Uint8Array, most: 255 }, rgba16f: { channels: 4, Type: Float16Array, most: 1 },
    r8: { channels: 1, Type: Uint8Array, most: 255 }, r32f: { channels: 1, Type: Float32Array, most: 1 },
    rg32f: { channels: 2, Type: Float32Array, most: 1 },
  };
  const steps = 65535;
  const part = (n: number) => n > 0 ? n < 1 ? n : 1 : 0;
  const patiences = { tick: 1500, calm: 90_000, held: 90_000, still: 90_000, export: 90_000 }, SOON = 100, TRIFLE = 10, LOOK = 500, GRACE = 2;
  const missing: (number | undefined)[] = [], asked = new Map<object, boolean>(), wishes = new Map<string | object, () => unknown>();
  const held = new WeakMap<object, number>(), full = new Set<string>(), shared = memory / 2, drawnSince = new Map<string, number>(), openers = new Set<() => void>();
  let stuck = false, taken = 0, fresh = 0, grown = 0, round = 0, patience: Order = "tick", shades: Uint8Array | undefined;

  function* palette() {
    if (shades) return;
    const bytes = new Uint8Array(new SharedArrayBuffer(steps + 1));
    for (let n = 0; n <= steps; n++) {
      bytes[n] = 255 * light.display(n / steps) + 0.5;
      if ((n & 1023) === 1023) yield;
    }
    shades ??= bytes;
  }

  function shade(n: number) {
    if (!shades) worked(palette());
    return shades![part(n) * steps + 0.5 | 0];
  }

  const trouble = (passing: Exclude<Passes, true>) => ({ message: troubles[passing], passing });
  const words = (bytes: Uint8Array) => new TextDecoder().decode(bytes.slice()).replace(/\0+$/, "").trim();

  const order = () => watch.node?.waiting && patience !== "export" ? "still" : patience === "preview" ? "tick" : patience;
  const hurries = () => order() === "tick", crowds = () => desks.values().some(desk => desk.waiting);
  function wait(cells: Int32Array, cell: number, old: number, builds = () => false) {
    const hurried = hurries();
    const building = () => stuck &&= hurried && builds();
    const start = wall(), rested = hurried && watch.node ? watch.rested - watch.node.rested : 0;
    let waits = false;
    const stands = (ms: number) => {
      for (const end = wall() + ms; ;) {
        const ended = Atomics.wait(cells, cell, old, Math.max(0, end - wall())) === "timed-out";
        if (Atomics.load(cells, cell) !== old) return false;
        if (ended) return true;
      }
    };
    const late = (ms: number) => {
      watch.beat();
      if (hurried) {
        for (let left = ms; left > 0; left -= GRACE) {
          if (!stands(building() ? 0 : Math.min(left, GRACE))) return false;
          stuck = true;
          if (building()) throw trouble("late");
        }
        return true;
      }
      if (patience !== "export" || !watch.waits) return stands(ms);
      for (let left = ms; left > 0; left -= waits ? 0 : LOOK) {
        if (!stands(Math.min(left, LOOK))) return false;
        const now = crowds();
        if (now !== waits) watch.waits?.(waits = now);
      }
      return true;
    };
    const awaited = watch.awaited = () => wall() - start;
    watch.rest?.();
    try {
      if (late(SOON)) {
        const starved = watch.starving();
        for (let ms = Math.max(0, patiences[order()] - SOON - rested); late(ms);)
          if ((ms = starved()) < TRIFLE) throw trouble("late");
      }
    } finally {
      watch.rest?.(awaited());
      watch.rested += awaited();
      api.probe.rest(awaited());
      watch.awaited = null;
      if (waits) watch.waits?.(false);
    }
    return Atomics.load(cells, cell);
  }

  async function stand(cells: Int32Array, cell: number, old: number) {
    const starved = watch.starving();
    let left = patiences.still;
    while (Atomics.load(cells, cell) === old) {
      const wait = Atomics.waitAsync(cells, cell, old, LOOK);
      if (!wait.async || await wait.value !== "timed-out" || crowds()) continue;
      if ((left -= LOOK) <= 0 && (left = starved()) < TRIFLE) throw trouble("late");
    }
  }

  const rung = new WeakSet<Int32Array>(), ORDERS = 8;
  function stands(cells: Int32Array) {
    if (!drawing || patience !== "preview" || !watch.landed || Atomics.load(cells, 0)) return true;
    if (rung.has(cells)) return false;
    drawing.orders = (drawing.orders ?? 0) + 1;
    if (drawing.orders > ORDERS) return true;
    rung.add(cells);
    listen(cells);
    return false;
  }

  function answer({ cells, note }: Slot, builds?: () => boolean) {
    if (!stands(cells)) throw trouble("late");
    const status = wait(cells, 0, 0, builds);
    if (status === DONE) return true;
    if (status === LOST) return false;
    throw status === CROWDED ? trouble("crowded") : { message: words(note) };
  }

  function formatOf(name: string) {
    if (!Object.hasOwn(formats, name)) fail("texture", "expected rgba8, rgba16f, r8, r32f or rg32f");
    return formats[name as Format];
  }
  const formatFor = (data: unknown, count: number) => (Object.keys(formats) as Format[]).find(format => data instanceof formats[format].Type && data.length === count * formats[format].channels);

  const isPicture = (value: unknown): value is Picture => "texture" in (about.get(value as object) ?? {});
  const shapeOf = (handle: Picture) => about.get(handle).texture;
  const unmadeOf = (handle: Picture) => {
    const data: unknown = buffers.get(handle);
    return isUnmade(data) ? data : null;
  };
  function known(handle: Picture): Picture | null {
    const late = unmadeOf(handle);
    return late ? late.samples && known(late.samples) : handle;
  }
  function real(handle: Picture): Picture {
    const late = unmadeOf(handle);
    return late ? real(late.read()) : handle;
  }

  class Seen {
    readonly view: (room?: Vector2, stretch?: boolean, pixels?: boolean) => Sight | null;
    readonly error: string | null;
    readonly failed: boolean;
    readonly unread: boolean;
    constructor(view: (room?: Vector2, stretch?: boolean, pixels?: boolean) => Sight | null, error: string | null, failed: boolean, unread: boolean) {
      this.view = view;
      this.error = error;
      this.failed = failed;
      this.unread = unread;
    }
  }

  const seenOf = (handle: Picture) => {
    const data: unknown = buffers.get(handle);
    return data instanceof Seen ? data : null;
  };

  const weights = new WeakMap<object, number>(), solid = new WeakSet<object>(), HEAVY = 64, MARKED = 16, OPENED = 3, FROZEN = 128;

  function weigh(value: unknown, visit?: Visit): number {
    if (typeof value === "string") return value.startsWith("\0") ? NaN : 1 + (value.length >> 4);
    if (typeof value === "function") return NaN;
    if (value === null || typeof value !== "object") return 1;
    const known = weights.get(value);
    if (known) return known;
    const extra = lists.extraOf(value);
    if (extra && visit) weigh(extra, visit);
    if (Array.isArray(value) && lists.supplied(value)) return NaN;
    if (lists.isPacked(value) || lists.isTable(value)) {
      if (visit) lists.far(value).forEach(visit);
      return NaN;
    }
    if (buffers.has(value)) {
      visit?.(value);
      return NaN;
    }
    if (lists.isTyped(value)) return lists.isColumn(value) && !(value.buffer instanceof SharedArrayBuffer) ? 1024 + (value.byteLength >> 3) : NaN;
    let weight = extra || isCollection(value) ? NaN : 1, most = 0;
    for (const item of contents(value)) {
      const own = typeof item === "number" ? 1 : weigh(item, visit);
      weight += own;
      if (typeof item === "object" && own > most) most = own;
      if (!visit && weight !== weight) return NaN;
    }
    if (weight >= MARKED && Object.isFrozen(value)) {
      weights.set(value, weight);
      if (most < HEAVY) solid.add(value);
    }
    return weight;
  }

  const know = (value: object, weight: number) => weights.set(value, weight);
  const isSolid = (value: unknown) => lists.isTyped(value) || solid.has(value as object);
  const isPlain = (value: unknown) => weigh(value) > 0;
  const isLight = (value: unknown) => weigh(value) < HEAVY;
  const isHeavy = (value: unknown) => weigh(value) >= HEAVY && (typeof value === "string" || lists.isTyped(value) || weights.has(value as object));

  function carries(spec: Branch, listed: boolean): boolean {
    const any = (specs?: Table<Kind> | readonly Kind[]) => !!specs && Object.values(specs).some(spec => carries(spec, listed));
    return ["any", "texture", "mesh"].includes(spec.type) || !!(spec.items && (listed && spec.items.fields || carries(spec.items, listed)) || any(spec.union) || any(spec.fields) || any(spec.parts) || spec.body && carries(spec.body, listed) || spec.index && carries(spec.index, listed) || spec.optional && carries(spec.optional, listed));
  }
  const carriesAny = (ports: Table<Kind>, listed: boolean) => Object.values(ports).some(spec => carries(spec, listed));
  const isCarrier = ({ shapes, outputs }: Pick<Step, "shapes" | "outputs">, listed = false) => carriesAny(shapes, listed) || carriesAny(outputs, listed);

  function carriersOf(plan: Plan) {
    let ids = carriers.get(plan);
    if (!ids) carriers.set(plan, ids = plan.values().filter(step => isCarrier(step, true)).map(({ id }) => id).toArray());
    return ids;
  }

  const far = lists.isFar;
  function bytesOf(given: Picture | Mesh) {
    const handle = isPicture(given) ? known(given) : given;
    if (!handle) return 0;
    const late = lateOf(handle), own = isPicture(handle) ? [(late ? late.samples : buffers.get(handle)) as Pixels | null].filter(data => !!data) : columnsOf(handle);
    const bytes = [...own, ...turned.get(handle)?.values() ?? []].reduce((sum, part) => sum + part.byteLength, 0);
    return bytes + (late?.remote?.bytes ?? 0) + (!own.length && !isPicture(handle) && late?.layered ? late.size : 0);
  }

  function lateOf(handle: Picture | Mesh): Late<unknown> | null {
    const data = buffers.get(handle);
    return isLate(data) ? data : null;
  }

  function failedIn(value: unknown, id: string) {
    let found: Late<unknown> | undefined;
    weigh(value, handle => {
      const late = !found && !far(handle) && lateOf(handle);
      if (late && late.failed?.by === id) found = late;
    });
    return found?.failed;
  }

  function columnsOf(handle: Mesh) {
    const data = buffers.get(handle);
    return Object.values((isLate(data) ? data.samples : data) ?? {});
  }

  function keep(handle: Handle, read = false): void {
    if (far(handle)) return void (read ? handle.read() : handle.keep());
    const late = lateOf(handle);
    if (isUnmade(late) && (read || late.from)) return keep(late.read(), read);
    if (read) late?.read();
    else if (late && !late.samples) late.keep();
    if (!isPicture(handle)) for (const column of columnsOf(handle)) if (far(column)) keep(column, read);
  }

  function hold(value: unknown): number {
    if (value === null || typeof value !== "object") return typeof value === "string" ? 2 * value.length : 8;
    const known = held.get(value);
    if (known) return known;
    if (lists.isTable(value)) return hold(lists.tableOf(value));
    if (lists.isTyped(value)) return value.byteLength;
    const extra = lists.extraOf(value);
    let bytes = extra ? hold(extra) : 0;
    if (buffers.has(value)) {
      keep(value);
      return bytes + bytesOf(value);
    }
    bytes += 32;
    if (lists.isPacked(value)) {
      const far = lists.far(value);
      for (const column of far) keep(column);
      bytes += lists.sizeOf(value, hold) * (far.length ? 1 : OPENED);
    } else for (const item of contents(value)) bytes += (Array.isArray(value) ? FROZEN : 16) + (typeof item === "number" ? 0 : hold(item));
    if (bytes >= HEAVY && Object.isFrozen(value)) held.set(value, bytes);
    return bytes;
  }

  function remember(id: string, state: unknown, before: unknown) {
    const more = hold(state) - hold(before);
    if (more <= 0) return;
    if (before && full.has(id)) throw trouble("full");
    grown += more;
  }

  function share(memories: () => Iterable<readonly [id: string, memory: unknown]>) {
    if (grown < shared / 16 && !full.size) return;
    const sizes = new Map<string, number>();
    for (const [id, memory] of memories()) sizes.set(id, Math.max(sizes.get(id) ?? 0, hold(memory)));
    let room = shared, left = sizes.size;
    grown = 0;
    full.clear();
    for (const [id, bytes] of [...sizes].sort(([, a], [, b]) => a - b)) {
      if (full.size || bytes > room / left--) full.add(id);
      room -= bytes;
    }
  }

  const land = (value: unknown) => weigh(value, handle => keep(handle, true));

  function handlesOf(sample: Sample) {
    let known = scans.get(sample);
    if (!known) {
      const found: Handle[] = [];
      for (const part of ["raw", "inputs", "value", "previous", "diagram"] as const) weigh(sample[part] ?? null, handle => found.push(handle));
      scans.set(sample, known = found);
    }
    return known;
  }

  function fields(node: object, add: Visit) {
    const seen = new Set<object>();
    function visit(value: unknown) {
      if (!value || typeof value !== "object" || seen.has(value)) return;
      seen.add(value);
      if (buffers.has(value) || far(value)) return add(value);
      if (lists.isPacked(value) || lists.isTable(value)) return lists.far(value).forEach(add);
      if (ArrayBuffer.isView(value) || weights.has(value)) return;
      if (value instanceof Map || value instanceof Set || Array.isArray(value)) {
        for (const child of contents(value)) visit(child);
      } else {
        for (const key of Object.keys(value)) visit(Object.getOwnPropertyDescriptor(value, key)?.value);
      }
    }
    for (const key of Reflect.ownKeys(node)) visit(Object.getOwnPropertyDescriptor(node, key)?.value);
  }

  function living(sims: readonly Sim[], extra: unknown) {
    const alive = new Set<object>();
    function add(handle: object) {
      if (alive.has(handle)) return;
      alive.add(handle);
      if (far(handle)) return handle.sources.forEach(add);
      if (!buffers.has(handle)) return;
      if (!isPicture(handle)) columnsOf(handle).forEach(add);
      const late = lateOf(handle);
      if (isUnmade(late) && late.samples) return add(late.samples);
      if (!late || late.samples) return;
      if (late.remote) late.remote.sources.forEach(add);
      else weigh(late.origin ?? null, add);
    }
    for (const { plan, state } of sims) {
      for (const { def } of plan.values()) if (def.local?.memory) fields(def.local.node, add);
      const ids = carriersOf(plan), { samples, observed, previews, late, next } = state;
      for (const known of new Set([samples, observed, previews])) if (known) for (const id of ids) {
        const sample = known.get(id);
        if (sample) handlesOf(sample).forEach(add);
      }
      for (const past of [late, next]) for (const value of past.values()) weigh(value ?? null, add);
    }
    weigh(extra, add);
    return alive;
  }

  function join() {
    if (!wishes.size || !desks.values().some(desk => desk.leaving)) return;
    const now = [...wishes.values()];
    wishes.clear();
    for (const wish of now) wish();
  }

  function tidy(sims: readonly Sim[], extra: () => unknown, waits: boolean) {
    join();
    if (fresh < SLACK && taken <= memory && !desks.values().some(desk => desk.restless)) return;
    const alive = living(sims, extra());
    taken = fresh = 0;
    for (const handle of alive) taken += isPicture(handle) ? unmadeOf(handle) ? 0 : bytesOf(handle) : far(handle) ? handle.bytes : 0;
    for (const desk of desks) desk.tend(alive, memory - taken, waits);
  }

  function flush() {
    round++;
    join();
    send();
  }

  function send() {
    desks.forEach(desk => desk.flush());
  }

  function rest() {
    for (const desk of desks) desk.tend(new Set(), Infinity, true);
  }

  function samplesOf(format: string, data: Uint8Array | Float32Array) {
    const { Type } = formats[format as Format] ?? formats.rgba8;
    return data instanceof Type ? data : new Type(data.buffer, data.byteOffset, data.byteLength / Type.BYTES_PER_ELEMENT);
  }

  const holdsLight = (format: Format) => format === "rgba16f";
  const entry = (format: Format): (c: number) => number => format === "rgba8" ? c => light.bytes[c] : formats[format].most === 1 ? c => c : c => c / 255;

  function filled(pairs: Pixels) {
    const out = new Float32Array(2 * pairs.length);
    for (let i = 0; i < pairs.length; i += 2) out.set([pairs[i], pairs[i + 1], 0, 1], 2 * i);
    return out;
  }

  function swapped(data: Uint8Array) {
    const out = data.slice(), words = new Uint32Array(out.buffer);
    for (let i = 0; i < words.length; i++) {
      const word = words[i];
      words[i] = word >>> 24 && word & 0xff00ff00 | (word & 0xff) << 16 | word >>> 16 & 0xff;
    }
    return out;
  }

  function turn(data: Pixels, from: Format | "bgra8", to: Format): Pixels {
    if (from === to) return data;
    if (from === "bgra8") return turn(swapped(data as Uint8Array), "rgba8", to);
    const { most, channels: step } = formats[from], { Type, most: full, channels } = formats[to], bytes = Object.is(Type, Uint8Array);
    const colored = step === 4, count = data.length / step, same = (n: number) => n;
    const share = holdsLight(from) ? (opacity: number) => 1 / Math.max(opacity, 1e-5) : holdsLight(to) ? (opacity: number) => opacity / most : () => 1;
    const enter = entry(from), leave = bytes ? shade : same, level = bytes ? (n: number) => 255 * part(n) + 0.5 : same;
    if (step === 2 && channels > 1) return to === "rgba16f" ? Float16Array.from(filled(data)) : turn(filled(data), "rgba16f", to);
    if (channels === 2) {
      const out = new Float32Array(2 * count);
      for (let i = 0; i < count; i++) for (let k = 0; k < 2; k++) out[2 * i + k] = enter(data[step * i + (colored ? k : 0)]) * (colored ? share(data[4 * i + 3]) : 1);
      return out;
    }
    if (channels === 1) {
      const out = new Type(count), painted = bytes ? (n: number) => shade(n) / 255 : light.display;
      const tone: (at: number) => number = step === 1 ? at => enter(data[at]) : step === 2 ? at => Math.hypot(data[at], data[at + 1])
        : at => painted(light.brightness(enter(data[at]), enter(data[at + 1]), enter(data[at + 2])) * share(data[at + 3])) * data[at + 3] / most;
      for (let i = 0; i < count; i++) out[i] = level(tone(step * i));
      return out;
    }
    const out = new Type(4 * count);
    for (let i = 0, at = 0; i < out.length; i += 4, at += step) {
      if (colored) {
        const part = share(data[at + 3]);
        for (let k = 0; k < 3; k++) out[i + k] = leave(enter(data[at + k]) * part);
        out[i + 3] = level(data[at + 3] / most);
      } else {
        out[i] = out[i + 1] = out[i + 2] = leave(enter(data[at]));
        out[i + 3] = full;
      }
    }
    return out;
  }

  function ownOf(handle: Picture) {
    const data = buffers.get(handle);
    return isLate(data) ? data.read() : data ?? fail("resource", "expected a live resource handle");
  }

  function read<F extends Format>(handle: Picture, format?: F): Samples[F];
  function read(given: Picture, format?: Format) {
    const handle = real(given), data = buffers.get(handle), own = shapeOf(handle).format;
    if (!format || format === own) return ownOf(handle);
    formatOf(format);
    let copies = turned.get(handle);
    if (!copies) turned.set(handle, copies = new Map());
    let copy = copies.get(format);
    if (copy && isLate(data) && data.readFault) data.read();
    if (!copy) {
      const drawn = own === "rgba16f" && format === "rgba8" && isLate(data) && data.turned(format);
      copy = drawn ? drawn.slice() : turn(ownOf(handle), own, format);
      copies.set(format, copy);
      fresh += copy.byteLength;
    }
    return copy;
  }

  function receive(format: Format, slot: Slot) {
    if (!answer(slot)) throw trouble("gone");
    return samplesOf(format, slot.data);
  }

  const bases = new WeakMap<Pixels, { width: number; height: number; data: Float32Array; left: Int32Array; start: number; work: Generator<void> }>();
  function baseOf(data: Uint8Array, width: number, height: number, side: number) {
    let base = bases.get(data);
    if (!base || base.width * side !== width || base.height * side !== height) {
      const source = new Uint32Array(data.buffer, data.byteOffset, width * height);
      const out = new Float32Array(new SharedArrayBuffer(16 * width * height / (side * side)));
      const left = new Int32Array(new SharedArrayBuffer(8));
      const work = reduce!({ source, out, left, width, side, light: light.bytes }, height / side);
      base = { width: width / side, height: height / side, data: out, left, start: wall(), work };
      bases.set(data, base);
    }
    return base;
  }

  function* sampled({ width, height, format }: Size & { readonly format: Format }, data: Pixels, columns: number, rows: number): Generator<void, Shrunk> {
    if (columns !== width || rows !== height) {
      const { channels, Type } = formats[format];
      const out = new Type(columns * rows * channels);
      const centers = format === "r32f" || format === "rg32f";
      for (let y = 0, i = 0; y < rows; y++, yield) {
        for (let x = 0; x < columns; x++) {
          const dx = centers ? 128 : (x * 149 + y * 53) & 255, dy = centers ? 128 : (x * 97 + y * 181) & 255;
          const u = Math.floor((x + dx / 256) * width / columns), v = Math.floor((y + dy / 256) * height / rows);
          const at = (v * width + u) * channels;
          for (let k = 0; k < channels; k++) out[i++] = data[at + k];
        }
      }
      data = out;
    }
    const shape = { width: columns, height: rows, format };
    return holdsLight(format) ? yield* shrinking(shape, data, columns, rows) : { ...shape, data };
  }

  function* helped({ width, height, format }: Size & { readonly format: Format }, data: Pixels, columns: number, rows: number, bell: Bell): Generator<void | Int32Array, Shrunk | undefined> {
    const { buffer, byteOffset: at } = data, { channels, Type } = formats[format];
    if (!reduce || width * height < ALONE || channels < 4 || !(data instanceof Type) || columns === width && rows === height || !(buffer instanceof SharedArrayBuffer)) return;
    yield* palette();
    const left = bell.cells = new Int32Array(new SharedArrayBuffer(8)), out = new Uint8ClampedArray(new SharedArrayBuffer(4 * columns * rows)), start = wall();
    yield* reduce({ width, height, columns, rows, linear: holdsLight(format), light: light.bytes, shades: shades!, buffer, at, out, left }, rows, 4);
    yield* landing(left, start);
    return Atomics.load(left, 0) ? undefined : { width: columns, height: rows, format: "rgba8", data: new Uint8Array(out.buffer) };
  }

  function* landing(left: Int32Array, start: number): Generator<Int32Array, void> {
    while (Atomics.load(left, 0) > 0 && wall() - start < 1000) yield left;
  }

  function* thumbnail(shape: Size & { readonly format: Format }, data: Pixels, columns: number, rows: number, carded: boolean, bell: Bell) {
    const { width, height, format } = shape;
    if (width * height >= 2 ** 21) yield;
    let side = Math.floor(Math.max(width, height) / 384);
    while (side > 1 && (width % side || height % side)) side--;
    if (reduce && format === "rgba8" && data.buffer instanceof SharedArrayBuffer && !(data.byteOffset % 4) &&
      width * height >= 2 ** 21 && Math.max(columns, rows) <= 320 && side >= 2 &&
      Math.max(width, height) <= 1024 * side && columns * side <= width && rows * side <= height) {
      const base = baseOf(data as Uint8Array, width, height, side);
      bell.cells = base.left.subarray(1);
      yield;
      while (!base.work.next().done) yield;
      yield* landing(base.left, base.start);
      if (!Atomics.load(base.left, 0)) {
        shape = { width: base.width, height: base.height, format: "rgba16f" };
        data = base.data;
      }
    }
    const view = (yield* helped(shape, data, columns, rows, bell)) ?? (yield* shrinking(shape, data, columns, rows));
    if (!carded) return view;
    return { ...view, format: "bgra8" as const, data: yield* coloring(view) };
  }

  function* mapColors(data: Pixels, format: Format, width: number, height: number, columns: number, rows: number): Generator<void, Shrunk> {
    const vector = format === "rg32f", gray = format === "r8", step = vector ? 2 : 1;
    const length = (i: number) => vector ? Math.sqrt(data[i] ** 2 + data[i + 1] ** 2) : Math.abs(data[i]);
    let most = 1;
    if (!gray) for (let i = 0; i < data.length; i += step) {
      const n = length(i);
      if (n > most && n < Infinity) most = n;
      if ((i & 4095) === 4096 - step) yield;
    }
    let unit = 1;
    while (unit * 10 <= most) unit *= 10;
    const top = gray ? 255 : unit * (most <= unit ? 1 : most <= unit * 2 ? 2 : most <= unit * 5 ? 5 : 10);
    const out = new Uint8Array(4 * columns * rows), area = width * height;
    const across = spans(width, columns), down = spans(height, rows);
    let left = 4096;
    for (let row = 0, j = 0; row < rows; row++, yield) {
      const ys = down[row];
      for (const xs of across) {
        let r = 0, g = 0, b = 0;
        for (let y = ys.first; y <= ys.last; y++) {
          const h = y === ys.first ? ys.left : y === ys.last ? ys.right : rows;
          for (let x = xs.first; x <= xs.last; x++) {
            if (--left === 0) { yield; left = 4096; }
            const i = step * (y * width + x), n = data[i], size = length(i);
            if (!(size > 0)) continue;
            const weight = h * (x === xs.first ? xs.left : x === xs.last ? xs.right : columns);
            const share = weight * Math.min(1, size / top);
            if (vector) {
              if (size === Infinity) continue;
              const u = n / size, v = data[i + 1] / size;
              r += share * (0.5 + 0.5 * u) ** 2;
              g += share * (0.5 + 0.433 * v - 0.25 * u) ** 2;
              b += share * (0.5 - 0.433 * v - 0.25 * u) ** 2;
            } else {
              r += n < 0 ? 0.05 * share : share;
              g += n < 0 ? 0.25 * share : share;
              b += share;
            }
          }
        }
        out[j++] = shade(r / area);
        out[j++] = shade(g / area);
        out[j++] = shade(b / area);
        out[j++] = 255;
      }
    }
    return { width: columns, height: rows, format: "rgba8", data: out };
  }

  function* shrinking({ width, height, format }: Size & { readonly format: Format }, data: Pixels, columns: number, rows: number): Generator<void, Shrunk> {
    const size = { width: columns, height: rows };
    if (columns === width && rows === height && format === "rgba8") return { ...size, format, data };
    yield* palette();
    if (formats[format].channels < 4) return yield* mapColors(data, format, width, height, columns, rows);
    if (columns === width && rows === height) {
      const out = new Uint8ClampedArray(data.length);
      for (let i = 0; i < out.length; i += 4) {
        if ((i & 16383) === 16380) yield;
        const a = data[i + 3];
        if (a > 0) {
          out[i] = shade(data[i] / a);
          out[i + 1] = shade(data[i + 1] / a);
          out[i + 2] = shade(data[i + 2] / a);
          out[i + 3] = a * 255;
        }
      }
      return { ...size, format: "rgba8", data: new Uint8Array(out.buffer) };
    }
    const out = new Uint8ClampedArray(4 * columns * rows);
    yield* shrink({ width, height, columns, rows, linear: holdsLight(format), light: light.bytes, shades: shades!, data, out });
    return { ...size, format: "rgba8", data: new Uint8Array(out.buffer) };
  }

  const printed = new WeakMap<object, WeakRef<Sight>>();
  function unprint(print: object) {
    const view = printed.get(print)?.deref();
    if (!view) return;
    const known = views.get(view.handle);
    if (known?.get(view.room)?.view === view) known.delete(view.room);
    view.print = undefined;
  }
  const painting = new WeakMap<Sight, Generator<void, Uint8Array>>();
  let end: number | undefined, drawing: { orders?: number } | undefined;
  function slice(until?: number, card?: { orders?: number }) {
    drawing = card;
    end = card && Math.min(until ?? Infinity, wall() + SLICE * 0.75);
  }
  const deadline = () => end ?? wall() + SLICE;

  function* coloring(view: Shrunk) {
    const data = view.data as Uint8Array;
    if (view.format === "bgra8") return data;
    const out = new Uint8Array(data.length);
    for (let i = 0; i < out.length; i += 4) {
      if ((i & 16383) === 16380) yield;
      if (!data[i + 3]) continue;
      out[i] = data[i + 2];
      out[i + 1] = data[i + 1];
      out[i + 2] = data[i];
      out[i + 3] = data[i + 3];
    }
    return out;
  }

  function print(view: Sight) {
    const work = painting.get(view) ?? coloring(view);
    const bytes = worked(work, waitForView() ? Infinity : deadline());
    if (!bytes) {
      painting.set(view, work);
      throw trouble("late");
    }
    painting.delete(view);
    return bytes;
  }

  function worked<T>(work: Generator<void | Int32Array, T>, until = Infinity): T | undefined {
    while (until === Infinity || wall() < until) {
      const { done, value } = work.next();
      if (done) return value;
      if (value) {
        if (until < Infinity) return undefined;
        const left = Atomics.load(value, 0);
        if (left) {
          const start = wall();
          Atomics.wait(value, 0, left, 100);
          api.probe.rest(wall() - start);
        }
      }
    }
    return undefined;
  }

  function fit({ width, height }: Size, [w, h]: Vector2): Vector2 {
    const scale = Math.min(1, w / width, h / height), side = (n: number) => Math.max(1, Math.round(n * scale));
    return [side(width), side(height)];
  }

  function ask(given: Picture, size: Vector2, wait: boolean, purpose: Purpose): Item | undefined {
    const open = unmadeOf(given);
    if (!wait && open?.from && !open.samples && !open.from.desk.free) return undefined;
    const handle = real(given), data = buffers.get(handle), shape = shapeOf(handle);
    const carded = purpose === "card", measure = purpose === "measure";
    const preview = wait && watch.node?.display && watch.node.step.def.background && !cards.has(given);
    const bell: Bell = {};
    let work: Generator<void | Int32Array, Shrunk>;
    if (!preview && isLate(data) && !data.samples && data.remote) {
      const to = { format: "bgra8" as const, place: (size: number) => sheet.take(size) };
      const ticket = data.glance(...size, wait, carded ? to : undefined, measure ? "measure" : "draw");
      return ticket && { ticket, place: ticket.place };
    } else work = measure ? sampled(shape, ownOf(handle), ...size) : thumbnail(shape, ownOf(handle), ...size, carded, bell);
    const ticket = { place: undefined, get cells() { return bell.cells; }, done: () => true, take(wait: boolean) {
      return worked(work, wait ? Infinity : deadline());
    } };
    return { ticket: ticket as Ticket };
  }

  let told = false, largest = 0;
  function tell() {
    if (!told) watch.landed?.();
    told = true;
  }

  function ring(item: Item) {
    const { cells } = item.ticket!;
    if (item.rings || !cells || !watch.landed) return;
    item.rings = true;
    listen(cells);
  }

  function listen(cells: Int32Array) {
    const landing = Atomics.waitAsync(cells, 0, 0);
    if (landing.async) void landing.value.then(tell);
    else tell();
  }

  function look(handle: Picture, room = ROOM, wait = false, purpose: Purpose = "draw", stretch = false): View | undefined {
    const side = (n: number, limit: number) => Math.max(1, Math.min(n, Math.round(limit)));
    largest = Math.max(largest, room[0] * room[1]);
    const size: Vector2 = stretch ? [side(handle.width, room[0]), side(handle.height, room[1])] : fit(handle, room);
    const store = purpose === "card" ? cards : views;
    const key = purpose === "card" ? room.join() : purpose + size.join();
    let known = store.get(handle);
    if (!known) store.set(handle, known = new Map());
    let item = known.get(key);
    const failed = item?.view?.error && item.view;
    if (item?.view && (item.round === round || !stale(item.view))) {
      saw(item);
      return item.view;
    }
    const seen = item?.seen ?? new Map<string, number>();
    if (item?.view) item = undefined;
    try {
      if (!item) {
        const asked = ask(handle, size, wait, purpose);
        item = asked && { ...asked, seen };
      }
      if (item) {
        saw(item);
        known.set(key, item);
      }
      if (item?.place) places.set(item.place, { known, key, item });
      if (item?.ticket) {
        const view = item.ticket.take(wait);
        if (view === null) known.delete(key);
        else if (!view && !wait) ring(item);
        item = view ? { view: { ...view, handle, room: key } as Sight, place: item.place, seen } : undefined;
      }
    } catch (error) {
      const { passing, by } = troubleOf(error);
      if (passing === "late") return undefined;
      const flaw: Flaw = { error: trace(error), passing: !!passing, by, handle, room: key };
      item = { view: failed && failed.error === flaw.error && failed.by === by ? failed : flaw, seen };
    }
    if (!item) return wait && !known.has(key) ? look(handle, room, wait, purpose, stretch) : undefined;
    if (purpose !== "card") for (const [other, prior] of known)
      if (!wanted(prior) && (prior.view || prior.ticket?.done())) known.delete(other);
    known.set(key, item);
    saw(item);
    return item.view ?? undefined;
  }

  function begin(id: string) {
    if (!drawnSince.has(id)) drawnSince.set(id, round);
    return round;
  }

  function saw(item: Item) {
    item.round = round;
    const { node } = watch;
    if (node?.display) item.seen!.set(node.id, round);
  }

  const wanted = ({ round: at, seen }: Item) => at === round || !!seen?.entries().some(([id, at]) => at >= (drawnSince.get(id) ?? Infinity));

  function stale({ error, passing, handle }: View) {
    const own = known(handle);
    return !!error && (passing || !!own && lateOf(own)?.samples !== null);
  }

  const under = ({ handle, room }: Asked) => cards.get(handle)?.has(room.join());
  function cardView({ handle, room, local }: Asked, wait: boolean) {
    if (local) return api.forFace(() => look(handle, room, wait, "card"));
    if (!api.probe.on || api.probe.preview) return look(handle, room, wait, "card");
    api.probe.preview = true;
    try { return look(handle, room, wait, "card"); } finally { api.probe.preview = false; }
  }

  let sweepDue = false;
  function collect(place: Spot) {
    if (!place.asked) return;
    sweepDue = true;
    const view = cardView(place.asked, false);
    if (view || !under(place.asked)) place.asked = undefined;
    if (view) place.shown = view;
  }

  const current = ({ handle, room, shown }: Spot) => shown?.handle === handle && shown.room === room;

  function follow(id: string, wanted: readonly (readonly [path: string, handle: Picture, room: Vector2, local: boolean])[], wait: boolean, again: () => unknown) {
    const old = rows.get(id), next = new Map<string, Spot>();
    wishes.delete(id);
    for (const [path, handle, room, local] of wanted) {
      const place = Object.assign(old?.get(path) ?? {}, { handle, room: room.join(), local }) as Spot;
      next.set(path, place);
      collect(place);
      if (place.shown && current(place) && !stale(place.shown) || place.asked && !wait) continue;
      const ask = { handle, room, local }, view = cardView(ask, wait);
      if (view) place.shown = view;
      else if (under(ask)) place.asked = ask;
      else wishes.set(id, again);
    }
    for (const [path, { shown, local }] of old ?? []) if (shown?.data && !next.has(path)) {
      const handle = Object.freeze({}) as Picture;
      about.set(handle, about.get(shown.handle));
      next.set(path, { handle, room: shown.room, local, shown: { ...shown, handle } });
    }
    if (next.size || old) sweepDue = true;
    if (next.size) rows.set(id, next);
    else rows.delete(id);
  }

  function sweep() {
    if (!sweepDue || !places.size) return;
    sweepDue = false;
    const used = new Set<unknown>();
    for (const row of rows.values()) for (const { shown, asked } of row.values()) {
      used.add(shown?.data);
      if (asked) used.add(cards.get(asked.handle)?.get(asked.room.join())?.place);
    }
    for (const [place, { known, key, item }] of places) {
      if (used.has(place)) continue;
      if (!item.ticket?.done()) { sweepDue = true; continue; }
      if (known.get(key)?.place === place) known.delete(key);
      places.delete(place);
      sheet.give(place);
    }
  }

  function blank(handle: Picture, note: string | null = null) {
    let known = blanks.get(handle);
    if (!known) blanks.set(handle, known = new Map());
    let made = known.get(note);
    if (!made) known.set(note, made = { handle, note });
    return made;
  }

  const emptyViews = { parts: new Map<Picture, View>(), blames: [], fault: undefined, list: [], late: false };
  function shownIn(id: string) {
    const row = rows.get(id);
    if (!row?.size) return emptyViews;
    const parts = new Map<Picture, View | ReturnType<typeof blank>>(), blames: View[] = [], places = [...row.values()];
    places.forEach(collect);
    let fault: string | undefined;
    for (const { handle, shown, local } of [...places.filter(current), ...places.filter(({ shown }) => shown), ...places]) {
      if (parts.has(handle)) continue;
      if (local) fault ??= shown?.error;
      const other = !local && !!shown && (shown.by ?? id) !== id;
      if (other) blames.push(shown);
      parts.set(handle, shown && !(other && shown.passing) ? shown : blank(handle));
    }
    return { parts, blames, fault, list: [...parts.values()], late: late(id) };
  }

  const late = (id: string) => {
    const row = rows.get(id);
    return !!row?.size && row.values().some(place => !current(place) || !!place.shown && stale(place.shown));
  };

  function roomFor(count: number): Vector2 {
    const share = Math.ceil(Math.sqrt(count)), side = (n: number) => Math.max(LEAST, Math.floor(n / share));
    return [side(ROOM[0]), side(ROOM[1])];
  }

  const want = (handle: object, pixels = false) => asked.set(handle, pixels || !!asked.get(handle));

  const failures = new WeakMap<Step, Map<string, string>>();
  const waitForView = () => !watch.node?.display || patience !== "preview";
  function viewOf(handle: Picture, pixels = false, room = ROOM, stretch = false): Sight | null {
    if (!isPicture(handle)) fail("glance", "expected a picture");
    const seen = seenOf(handle);
    if (seen?.unread) {
      want(handle, pixels);
      return null;
    }
    const view = seen ? seen.view(pixels ? undefined : room, stretch, pixels) : look(handle, room, waitForView(), pixels ? "measure" : "draw", stretch);
    if (view === undefined) throw trouble("late");
    if (watch.node?.display && view?.passing && view.error) {
      const { step, id } = watch.node, by = view.by ?? id;
      let errors = failures.get(step);
      if (!errors) failures.set(step, errors = new Map());
      errors.set(by, view.error);
      if (by !== id) return null;
    }
    const error = seen ? seen.error : view?.error;
    if (error) throw new Retold(error);
    return view as Sight | null;
  }

  function glance(handle: Picture, room = ROOM) {
    const view = viewOf(handle, true, room);
    if (!view) return null;
    const { width, height, format: own } = view, samples = view.data as Pixels | null | undefined, { format } = shapeOf(handle), kind = formats[format].channels === 4 ? "rgba8" : format;
    if (!samples) {
      missing.push(view.number);
      want(handle, true);
      return null;
    }
    return { width, height, data: own === kind ? samples.slice() : turn(samples, own, kind) };
  }

  function comes(handle: Picture) {
    const seen = seenOf(handle);
    return !!seen && !seen.view() && !seen.error && !seen.unread;
  }

  function faultOf(handle: Picture, room?: Vector2) {
    const seen = seenOf(handle);
    if (!seen) return look(handle, room, waitForView(), "draw", !!room)?.error ?? null;
    if (seen.unread) want(handle);
    if (seen.error && !seen.failed) throw new Retold(seen.error);
    return seen.error ?? null;
  }

  function pose(id: string, wanted: Picture) {
    const stands = (handle: Picture) => lateOf(real(handle))?.remote?.stands ?? true;
    const last = stands(wanted) ? undefined : rows.get(id)?.values().find(({ handle, shown }) => handle === wanted && !!shown && !shown.error && buffers.has(shown.handle))?.shown;
    const handle = real(last?.handle ?? wanted), { width, height } = shapeOf(handle);
    let ticket: Ticket | undefined;
    return { handle, late: !!last, take() {
      const data = buffers.get(handle);
      if (!isLate(data) || data.samples || !data.remote) return read(handle, "rgba8");
      ticket ??= data.glance(width, height, false);
      const view = ticket?.take(false);
      if (view === null) ticket = undefined;
      return view ? turn(view.data as Pixels, view.format as Format, "rgba8") : undefined;
    } };
  }

  let sitting: { readonly who?: string; at: number; handle?: Picture } = { at: 0 };
  function portrait(who: string, handles: readonly Picture[], wait: boolean, telling: (pixels: Pixels) => boolean): Sight | null | undefined {
    const room: Vector2 = [960, 600];
    if (sitting.who !== who) sitting = { who, at: 0 };
    for (; sitting.at < handles.length; sitting.at++) {
      const handle = sitting.handle ??= handles[sitting.at], view = look(handle, room, wait);
      if (!view) {
        wishes.set(portrait, () => look(handle, room));
        return undefined;
      }
      sitting.handle = undefined;
      if (view.data && (view.format === "rgba8" || view.format === "bgra8") && telling(view.data as Pixels)) {
        sitting = { at: 0 };
        return { ...view, format: "rgba8", data: turn(view.data as Pixels, view.format, "rgba8") };
      }
    }
    sitting = { at: 0 };
    return null;
  }

  return {
    Seen, ROOM, failures, card: Object.freeze({ opens: (start: () => void) => void openers.add(start), column: lists.register, isColumn: lists.isFar, wait, stand, answer, trouble, words, goOn: (quietly?: boolean) => (order() === "tick" || order() === "calm") && goOn(quietly), get patient() { return patience === "export" && !!watch.waits; }, get hurried() { return hurries(); }, get strict() { return order() === "still" || patience === "export"; }, get maker() { return watch.node?.id; }, drawn, wall, needs(proof: object) { const holder = watch.node ?? watch.run; if (holder) (holder.proofs ??= new Set()).add(proof); } }), patient(kind: Order) {
      const before = patience;
      patience = kind;
      return before;
    }, renew() { desks.forEach(desk => desk.renew()); }, isCarrier, isPicture, shapeOf, bytesOf, formatOf, formatFor, known, real, read, swapped, turn, samplesOf, receive, find: weigh, isPlain, isLight, isHeavy, isSolid, know, hold, remember, retain: (node: object) => fields(node, keep), share, land, tidy, flush, send, tell, heard: () => void (told = false), largest() { const area = largest; largest = 0; return area; }, rest, sweep, follow, fit, shrinking, slice, print, printed, unprint, shownIn, late, blank, roomFor, viewOf, glance, missing, asked, want, comes, faultOf, pose, portrait, failedIn,
    open: () => openers.forEach(start => start()), begin, finish: (id: string, since: number) => void drawnSince.set(id, since),
    enlist: (desk: Desk) => desks.add(desk), grow(bytes: number) { fresh += bytes; }, leave(id: string) {
      drawnSince.delete(id);
      if (rows.delete(id)) sweepDue = true;
      wishes.delete(id);
    }, rows,
  };
};
