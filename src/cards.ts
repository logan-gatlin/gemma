import { keyboard, shades } from "../libraries/core/internal.ts";
import { cost, gap, reach, type Pulled as Drag, type Reached, type Room } from "./aim.ts";
import type { Color, Ends, Kind, Mesh, Picture, Table, Vector2 } from "../libraries/core/index.ts";
import type { Background, Body, Built, Clock, Columns, Config, Def, Draft, Drawing, Drawn, Entry, Everything, FaceRequest, Fail, Far, Glimpse, Kinds, Line, Media, Memory, Pixels, Plan, Results, Seen, Shared, Show, Sight, Simulation, Source, State, Step, Steps, Strip, Toolkit, Values, View, Wants, Card } from "./types.ts";

type Surroundings = Shared & Values & Kinds & Media & Steps & {
  readonly radio: import("./types.ts").Radio; readonly groups: ReturnType<typeof import("./groups.ts").default>; readonly background: Background; readonly Simulation: { tickAt(seconds: number, hz: number): number }; seen(step: Step | undefined, sample: Seen | undefined, wants?: Wants): Seen | undefined;
  tidy(sim: Simulation, state: State): void; faultOf(id: string): string | null | undefined; readWarnings(): boolean; works(step: Step | undefined, sample: Seen | undefined): boolean;
}
interface Shipped { readonly text?: string; readonly build?: (current: () => object) => Toolkit }
type Side = "input" | "output";
type Bytes = (part: ArrayBufferView) => number;
type Noted = View | ReturnType<Media["pictures"]["blank"]>;
type Lent = readonly [value: null | false | Noted | Mesh, read?: unknown, words?: boolean, pixels?: boolean];
type Medium =
  | readonly [handle: null, data: number | null, told?: unknown, late?: boolean]
  | readonly [handle: false, data: number | null, told?: boolean | string, late?: boolean]
  | readonly [handle: Drawn | Built, data: readonly [width: number, height: number, format: Sight["format"], bytes: number] | Table<number> | null, told?: string | null, late?: boolean, model?: Built];
interface Loan { readonly number: number; readonly parts: ReadonlySet<number> }
type Summary = Pick<Seen, "counts" | "diagram" | "place">;
interface Sent extends Pick<Seen, "inputs" | "busy" | "item" | "all">, Summary {
  readonly value: Results | null; readonly memory: Results; readonly wants: number; readonly apart: number; readonly error: string | null; readonly waits: boolean; readonly media: readonly number[]; readonly looks: readonly Noted[];
}
interface Request { readonly checks?: readonly string[] | null; readonly channels: readonly string[]; readonly first: number; readonly released: readonly number[]; readonly visible: readonly string[] | null; readonly later: readonly string[]; readonly again: readonly string[] | null; readonly asks: readonly (readonly [string, readonly string[]])[]; readonly inspect?: { readonly from: Source; readonly to: Source; readonly late?: boolean } | null; readonly layout?: boolean; readonly picks: readonly number[]; readonly fresh?: boolean; readonly last: number; readonly whole?: boolean }
interface Hand { readonly begin?: boolean; readonly gesture?: string; readonly x?: number; readonly y?: number; readonly dx?: number; readonly dy?: number; readonly binding?: string; path?: unknown; readonly data?: unknown; readonly rules?: { readonly words?: boolean }; [name: string]: unknown }
interface Grab { readonly id: string; readonly settings: Config; readonly start: Config; readonly from: object; readonly dx: number; readonly dy: number; readonly touched: Set<string> }
interface Pulled { readonly id: string; readonly start: Config; readonly clock: Clock; readonly cache?: Seen; readonly sets: Results; readonly from: object; readonly grown: Record<string, string>; readonly base?: number; number?: number }
interface Ahead { readonly begin?: boolean; readonly steps: readonly (readonly [name: null, updates: Config] | readonly [name: string, event: Hand])[] }
interface Windows { readonly monitors: readonly unknown[]; readonly open: Table<unknown> }
interface Painting {
  readonly lane: Vector2; readonly tickets: readonly number[];
  readonly fresh?: boolean; readonly whole?: boolean; readonly clock: Clock & { readonly groups?: Table<Clock> }; readonly visible: readonly string[]; readonly later: readonly string[]; readonly media: readonly (readonly [number: number, data: Medium, first: number])[];
  readonly rows: readonly (readonly [id: string, row: readonly [inputs: Results | null, value: Results | null, all: unknown, memory: Results | null, busy: boolean, item: Seen["item"] | null, error: string | null, waits: boolean, summary?: Summary], numbers: readonly number[], plain: boolean])[];
  readonly motion?: boolean; readonly windows?: Windows; readonly held?: string; readonly popup?: { readonly node: string; readonly key: string } | null; readonly faces?: Table<FaceRequest>; readonly ahead?: Ahead;
}
interface Screen {
  readonly now: number; readonly still: boolean; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: FaceRequest;
}
interface Handle extends Room { readonly name?: string; readonly path?: string; readonly rules?: object; readonly scrubs?: boolean; readonly action?: string; readonly data?: object; readonly size: Vector2 }
interface Aim { readonly to: unknown; readonly handles: readonly Handle[]; readonly zoom: number; readonly beyond: number }
interface Offered {
  readonly step: Step; readonly sample?: Seen; readonly clock: Clock; readonly memory: Results;
}
interface Motion {
  readonly now: number; readonly still: boolean; moving: boolean; tracks?: unknown; views?: unknown[]; lines?: Motion; until?: number; late?: boolean;
}
type Written = number | string;
interface Sheet { readonly used: number[]; lives(number?: number): boolean; number(content: unknown, used?: readonly number[]): number }
interface Told { readonly text: string; readonly used: readonly number[]; readonly looks: Table<Written>; readonly commands?: readonly Written[]; number?: number }
interface Looks { readonly card?: Card; readonly surface?: Card; readonly lines?: readonly Line[] }
interface Shown {
  readonly step: Step; readonly cache?: Seen; readonly toolkit: Toolkit; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: FaceRequest; readonly timeout: Step["displayTimeout"]; readonly text: string;
  readonly used: readonly number[]; readonly looks: Looks; readonly tracks: unknown; readonly views?: readonly unknown[]; readonly lines: Motion["lines"]; readonly until?: number; readonly moving: boolean;
}
interface Described {
  readonly code_error?: { readonly message: string; readonly place?: readonly number[] };
  readonly card?: Card; readonly popup?: { readonly name: string; surface?: Card }; readonly error?: string | null; readonly busy?: boolean; readonly item?: Seen["item"]; readonly media_error?: string;
  readonly lines?: readonly Line[]; readonly driven?: Results; readonly limits?: Results; readonly counts?: readonly Table<number>[];
}

export default (api: Surroundings) => {
  "use strict";
  const {
    toolkit: shippedToolkit, toolkitText, lists, watch, serialize, deserialize, probe, clocks, graph, enter,
    leave, Undrawn, isUnmade, each, retry, buffers, about, formed, withFields, columnsOf, PIECE, written, spelled, spell, posted, unposted, settleAll, settle, trace, troubleOf, tookTooLong,
    reason, mapRecord, Print, settled, snapshot, sentence, resolveInputs, hand, lookWith, pairOf, limited, declared, resolveOutputs, localValues, buildPlan, within, saidKind,
    pictures, items, tidy, sameValue, bulk, definitions, faultOf, background, arriving, wireValue, works, seen, excuse, keepLook, mold, models,
  } = api, fail: Fail = api.fail, plain: Values["plain"] = api.plain;
  const { freezeTree } = lists;
  let toolkit: Toolkit & { locate(stack: string): string }, editorUi = false, motionFrame: Motion | undefined, cardNow: { at: string; count: number; refresh?: Drawing["refresh"]; readonly [fact: string]: unknown } | undefined, handNow: object | undefined, mediaErrors: Set<string> | undefined, cardError: (() => string | null) | undefined, cardWaits: typeof cardError;
  Object.defineProperty(globalThis, Symbol.for("gemma.ui"), { get: () => toolkit });
  const grabbed = new Map<string, Grab>();
  const pulls = new Map<string, Pulled>();
  function letGo() {
    grabbed.clear();
    pulls.clear();
  }
  function grabbedStarts() {
    for (const [key, { id }] of grabbed) if (!graph.live.plan.has(id)) grabbed.delete(key);
    const kept: unknown[] = [...grabbed.values()].map(({ start }) => start);
    for (const { sample, memory } of offered.values()) kept.push(sample?.inputs, sample?.value, memory);
    for (const { cache } of pulls.values()) kept.push(cache?.inputs, cache?.value, cache?.memory);
    return kept;
  }
  const locate = (stack: string) => toolkit?.locate(stack) ?? stack;

  function installUi(source?: Shipped | null, editor?: boolean) {
    const next = assembled(source);
    if (!next.gp || typeof next.whole !== "function" || typeof next.lineIn !== "function")
      fail("ui", "invalid toolkit");
    following = undefined;
    toolkit = next;
    editorUi = editor ?? editorUi;
    for (const step of graph.live.plan.values()) {
      step.layout = undefined;
      step.displayTimeout = undefined;
    }
  }

  const portCap = () => toolkit.portCap();

  function placesIn(source: string) {
    const lines = source.split("\n"), files: { readonly name: string; readonly start: number }[] = [], marker = "// @gemma-ui ";
    lines.forEach((line, i) => {
      if (line.startsWith(marker)) files.push({ name: line.slice(marker.length), start: i + 1 });
    });
    return (stack: string) => stack.replace(/(?:gemma:)?ui\.ts(?:\?gemma=\d+)?:(\d+):/g, (match, n) => {
      const line = Number(n) - 2;
      const file = files.findLast(f => f.start < line);
      return file ? "ui/" + file.name + ":" + (line - file.start) + ":" : match;
    });
  }

  function assembled(source?: Shipped | null) {
    let places: ReturnType<typeof placesIn> | undefined;
    const locate = (stack: string) => /ui\.ts[:?]/.test(stack) ? (places ??= placesIn(source?.text ?? toolkitText?.() ?? ""))(stack) : stack;
    try {
      return { ...(source?.build ?? shippedToolkit as NonNullable<Shipped["build"]>)(() => ({ keyboard, shades, motion: motionFrame, card: cardNow, hand: handNow })), locate };
    } catch (error) {
      if (error instanceof Error && typeof error.stack === "string") error.stack = locate(error.stack);
      throw error;
    }
  }

  function failureOf(handle: Picture | Mesh): string | null {
    const data: unknown = buffers.get(handle);
    if (!data) fail("resource", "expected a live resource handle");
    if (data instanceof pictures.Seen || data instanceof Undrawn && data.remote) return pictures.faultOf(handle as Picture);
    const error = data instanceof Undrawn ? data.failure() : null;
    return error ?? (isUnmade(data) ? failureOf(data.read()) : null);
  }

  function mediaError(handle: Picture | Mesh) {
    if (!mediaErrors) fail("mediaError", "only a display can go on without a picture");
    const error = failureOf(handle);
    if (error !== null) {
      const cache = watch.node?.cache;
      pictures.find([cache?.inputs, cache?.value, cache?.all?.inputs, cache?.all?.outputs], part => {
        if (part === handle) mediaErrors!.add(error);
      });
    }
    return error;
  }

  const nodeError = () => cardError?.() ?? null, nodeWaits = () => cardWaits?.() ?? null;
  class Rows<T extends { readonly media: readonly number[] }> extends Map<string, T> {
    readonly held = new Map<number, number>();
    override set(id: string, row: T) {
      if (this.held.size) this.release(id);
      for (const number of row.media) this.held.set(number, (this.held.get(number) ?? 0) + 1);
      return super.set(id, row);
    }
    private release(id: string) {
      for (const number of this.get(id)?.media ?? []) {
        const count = this.held.get(number)! - 1;
        if (count) this.held.set(number, count);
        else this.held.delete(number);
      }
    }
    override delete(id: string) {
      this.release(id);
      return super.delete(id);
    }
    override clear() {
      this.held.clear();
      super.clear();
    }
  }

  const sent = { rows: new Rows<Sent>(), flowing: null as readonly string[] | null, serial: 0, numbers: new WeakMap<object, Loan>(), texts: new Map<string, Loan>(), met: new WeakSet() }, BRIEFLY = 1024;

  const { isPicture } = pictures, textured = (told: Medium[0]): told is Drawn => !!told && "texture" in told;
  const inPieces = (item: unknown): boolean => item !== null && typeof item === "object" && (written.has(item) || !((item as readonly unknown[]).length > 1024) &&
    pictures.find(item) >= PIECE && Object.values(item).some(inPieces));

  const UNREAD = "unread", learned = new WeakMap<Def, { names: Wants; readonly apart: Map<string, ReadonlySet<string>> }>(), nothing: Wants = new Set<string>(), everything: Wants = { has: () => true, size: -1, *[Symbol.iterator]() {} }, HELD = "memory.", ALL = "*";
  function wantsOf(step: Step | undefined, whole: boolean | undefined): Wants {
    const kind = step && definitions.get(step.kind);
    const wants = kind && learned.get(kind)?.names || nothing;
    return whole ? { ...everything, size: -1 - wants.size, has: name => !name.endsWith(" columns") || wants.has(name) } : wants;
  }

  const isApart = (value: unknown) => (lists.isPacked(value) || lists.isTable(value)) && lists.far(value).length > 0;
  const apartIn = (id: string) => learned.get(definitions.get(graph.live.plan.get(id)?.kind ?? "")!)?.apart;
  const reads = (id: string, wants: Wants, name: string, value: unknown) => wants.has(name) && (!isApart(value) || !!apartIn(id)?.get(id)?.has(name));
  function learn(asked: Request["asks"]) {
    const { samples, previews = samples, observed = previews } = graph.live.state;
    for (const [id, names] of asked) {
      const step = graph.live.plan.get(id), kind = definitions.get(step?.kind ?? ""), sides = sidesOf(seen(step, observed.get(id), wantsOf(step, false)) ?? {});
      const apart = names.filter(name => sides.some(([side, ...groups]) => name.startsWith(side) && groups.some(ports => isApart(ports?.[name.slice(side.length)]))));
      if (!kind) continue;
      const known = learned.get(kind) ?? { names: nothing, apart: new Map<string, ReadonlySet<string>>() };
      known.names = new Set([...known.names, ...names]);
      if (apart.length) known.apart.set(id, new Set([...known.apart.get(id) ?? [], ...apart]));
      learned.set(kind, known);
    }
  }

  function mediaData(bytes: Bytes, value: Lent[0], read: unknown, words?: boolean): Medium {
    if (value === null) return [null, words ? null : bytes(read instanceof Uint8Array ? read : new Uint8Array(serialize(read))), words ? read : undefined];
    if (value === false) try {
      return read ? [false, bytes(Array.isArray(read) ? spelled.get(read) ?? spell(read) : lists.numbersOf(read as Strip, 0) as Float64Array), Array.isArray(read)] : [false, null, UNREAD];
    } catch (error) {
      return [false, null, trace(error), troubleOf(error).passing === "late"];
    }
    if ("handle" in value) {
      const { handle, width, height, format, data, error, note = error } = value as Sight & { readonly error?: string; readonly note?: string | null };
      return [about.get(pictures.known(handle) ?? handle), data ? [width, height, format, bytes(data as Pixels)] : null, note, !!error, typeof read === "object" ? about.get(read as Mesh) : undefined];
    }
    const samples = (data: Columns) => Object.fromEntries(Object.entries(columnsOf(data)).map(([k,v]) => [k,bytes(v)]));
    const data = buffers.get(value), told = about.get(value);
    if (!read || !data) return [told, null, UNREAD];
    try {
      return [told, api.forFace(() => samples(data instanceof Undrawn ? data.read() : data as Columns))];
    } catch (error) {
      if (!(data instanceof Undrawn)) throw error;
      return [told, null, trace(error), troubleOf(error).passing === "late"];
    }
  }

  function memoryOf(step: Step, sample: Seen): Results {
    const state = (step.spread.length ? sample.memory : sample.previous?.state) as Results | null;
    const report = background.job(step.id)?.report ?? (!step.spread.length && sample.report);
    const curve = sample.curve && (!step.spread.length || sample.curve.picks === items.picks);
    return state || report || curve ? { ...state, ...report, ...curve && { curve: sample.curve } } : nothingHeld;
  }
  const looksOf = (step: Step | undefined, sample: Seen | undefined) => !step?.media.looks || !sample || sample.error && !step.spread.length ? [] : Object.values(step.media.looks);
  const wantedNames = new WeakMap<Wants, readonly string[]>();
  function heldNames(wants: Wants) {
    if (wants.has("memory")) return;
    let names = wantedNames.get(wants);
    if (!names) {
      names = [...wants].filter(name => name.startsWith(HELD) && !name.includes(" ")).map(name => name.slice(HELD.length));
      wantedNames.set(wants, names);
    }
    return names;
  }

  function heldBy(step: Step, memory: Results, names: readonly string[] | undefined): Results {
    if (names?.length === 0) return nothingHeld;
    const facts = Object.fromEntries([...names ? [] : [[ALL, true] as const], ...(names ?? Object.keys(memory)).map(name => [name, typeof memory[name] === "function" ? step.media.looks?.[name]?.made ?? null : memory[name]] as const)]);
    return api.groups.away("") ? portion(facts) : facts;
  }
  const nothingHeld: Results = Object.freeze({});
  const lengthsOf = (ports: Results) => lists.view(ports, value => lists.isPacked(value) || Array.isArray(value) ? { length: value.length } : value);
  function sameParts(a: Results | undefined, b: Results) {
    if (a === b || !a) return a === b;
    const before = Object.keys(a), after = Object.keys(b);
    return before.length === after.length && after.every((name, i) => name === before[i] && a[name] === b[name]);
  }

  const refusedBy = ({ entry }: Step) => entry.interface.refused ?? {};
  const savedValue = (step: Step, key: string) => Object.hasOwn(refusedBy(step), key) ? refusedBy(step)[key].value : step.config[key];
  const complaintOf = (step: Step, sample: Seen | undefined, { list } = pictures.shownIn(step.id)) => sample?.error ?? faultOf(step.id) ??
    (step.entry.interface.refused && !list.some(view => "error" in view && view.error) ? Object.values(step.entry.interface.refused)[0]?.message : null) ?? null;

  const SHARE = 1 / 8, PAUSE = 500;

  function lookAt(step: Step, root: Seen, { raw, inputs = {}, value, item = [] }: Seen, memory: Results, name: string, { wait, count }: { readonly wait?: boolean; readonly count: number }) {
    const { id, settings, runner, spread, media: { looks } } = step, old = looks?.[name], basis = [settings, inputs, value, memory], moment = api.groups.clock(step.entry.owner);
    if (old && !old.late && sameValue(old.basis, basis) && (old.moment === undefined || old.moment === moment.tick)) return;
    const rest = old && !wait ? old.wait && sameValue(old.basis[0], settings) ? old.wait : old.fault && old.late ? PAUSE : old.cost * (sameValue(old.basis[0], settings) ? count / SHARE : 1) : 0;
    if (old && clocks.wall() - old.at < rest) return void (old.late = true);
    const { both, make } = lookWith(runner, memory[name] as Show, inputs, { inputs, outputs: value ?? {}, state: memory });
    const whole = spread.length ? items.both(step, root.inputs ?? {}, { inputs: root.inputs ?? {}, outputs: root.value, state: (root.previous as Memory | null | undefined)?.state ?? null }) : undefined;
    const draft: Draft = { effects: { drawn: old?.drawn } }, look = { name, basis, made: undefined as unknown }, start = probe.on ? probe.now() : 0;
    let fault: string | undefined, timed = false;
    const frame = enter(step, raw, { clock: moment, draft, look, all: pairOf({ both, whole, ...item.reduce<Draft>((outer, [at]) => ({ outer, at }), {}) }) });
    try {
      look.made = api.forFace(() => clocks.within(moment, make, () => { timed = true; }));
    } catch (error) {
      fault = excuse(draft.effects ??= {}, error, moment);
      if (draft.effects.late) look.made = old?.made;
    }
    keepLook(step, frame, fault, timed);
    leave(null);
    if (probe.on) probe.add("look", id, start);
  }

  const sidesOf = ({ inputs, value, all }: Partial<Seen>) => [["inputs.", inputs, all?.inputs], ["outputs.", value, all?.outputs], [HELD, undefined, all?.memory]] as const;
  function portion<T>(value: T): T {
    let left = 4096, letters = 16384, images = 3;
    function small(item: unknown): unknown {
      if (left-- <= 0) return null;
      if (typeof item === "string") {
        const text = item.slice(0, letters);
        letters -= text.length;
        return text;
      }
      if (!item || typeof item !== "object") return item;
      if (isPicture(item) || models.has(item as Mesh)) return images-- > 0 ? item : null;
      if (item instanceof Float32Array || item instanceof Float64Array) {
        const count = Math.min(item.length, left & ~1);
        left -= count;
        return count < item.length ? item.subarray(item.length - count) : item;
      }
      if (lists.isPacked(item) || Array.isArray(item)) {
        if (lists.isPacked(item) && item.layout.rows && !item.far && item.rows) return small(item.rows);
        const width = lists.isPacked(item) ? item.layout.widths.reduce((sum, width) => sum + Math.max(1, width), 0) : 1;
        const n = Math.min(item.length, Math.floor(left / Math.max(1, width)), 1024);
        const at = (i: number) => n === 1 ? 0 : Math.floor(i * (item.length - 1) / (n - 1));
        if (lists.isPacked(item)) {
          left -= n * width;
          if (!n && item.length) return lists.mark([]);
          return n === item.length ? item : lists.thin(item, Array.from({ length: n }, (_, i) => at(i)));
        }
        let changed = n !== item.length;
        const result = [];
        for (let i = 0; i < n && left > 0; i++) {
          const original = item[at(i)], next = small(original);
          changed ||= original !== next;
          result.push(next);
        }
        return changed || result.length !== item.length ? lists.mark(result) : item;
      }
      if (!lists.isRecord(item)) return item;
      let changed = false;
      const result: Record<string, unknown> = Object.create(null);
      for (const key in item) {
        const original = (item as Results)[key], next = small(original);
        changed ||= original !== next;
        result[key] = next;
        if (left <= 0) return result;
      }
      return changed ? result : item;
    }
    return small(value) as T;
  }

  function countsOf(step: Step, inputs?: Results, value?: Results) {
    const isList = ({ type, optional, union }: Kind): boolean => optional ? isList(optional) : union?.some(isList) ?? ["array", "points"].includes(type);
    const listed = step.listed ??= [step.shapes, step.outputs].map(ports => Object.keys(ports).filter(key => isList(ports[key])));
    return [inputs, value].map((ports, side) =>
      Object.fromEntries(listed[side].flatMap((key): (readonly [string, number])[] => {
        const list = ports?.[key] as { readonly length?: number } | null;
        return list?.length === undefined ? [] : [[key, list.length]];
      })));
  }

  function glimpse(step: Step | undefined, root: Seen | undefined, wants: Wants) {
    const sample = seen(step, root, wants);
    if (sample?.diagram && !step?.spread.length && !step?.doors.length)
      return { ...sample, inputs: sample.inputs && lengthsOf(sample.inputs), value: lengthsOf(sample.value) };
    if (!sample || !api.groups.away("")) return sample;
    const counts = step && countsOf(step, sample.inputs, sample.value);
    return { ...sample, counts, inputs: portion(sample.inputs), value: portion(sample.value), all: portion(sample.all) };
  }

  function wantedIn(id: string, wants: Wants, sample: Seen, facts: unknown) {
    const wanted: (readonly [path: string, handle: Picture, room: Vector2, local: boolean])[] = [], rooms = new Map<Picture, Vector2>(), sides = sidesOf(sample);
    const add = (path: string, room: Vector2, local = false) => {
      if (api.groups.away("")) room = [Math.min(room[0], 160), Math.min(room[1], 96)];
      const seen = new Set<Picture>();
      return (value: Picture | Mesh | Far) => {
        const handle = isPicture(value) ? value : models.get(value);
        if (!handle || seen.has(handle)) return;
        const own = rooms.get(handle) ?? room;
        rooms.set(handle, own);
        wanted.push([path + seen.size, handle, own, local || value !== handle]);
        seen.add(handle);
      };
    };
    for (const [side, ports] of sides) for (const port in ports) if (wants.has(side + port))
      pictures.find(ports[port], add(side + port + " ", pictures.ROOM));
    for (const [side, , every] of sides) for (const port in every) if (wants.has(side + port))
      pictures.find(every[port], add("all " + side + port + " ", pictures.roomFor(every[port].length)));
    let count = 0;
    pictures.find(facts, handle => { if (isPicture(handle) || models.has(handle)) count++; });
    pictures.find(facts, add("facts ", pictures.roomFor(count), true));
    return wanted;
  }

  function follow(id: string, whole: boolean | undefined, wants: Wants, sample: Seen, memory: Results) {
    pictures.follow(id, wantedIn(id, wants, sample, Object.values(memory)), !!whole, () => {
      const { samples, previews = samples, observed = previews } = graph.live.state, step = graph.live.plan.get(id);
      const wants = wantsOf(step, false), sample = glimpse(step, observed.get(id), wants);
      if (sample) follow(id, false, wants, sample, step ? heldBy(step, memoryOf(step, sample), heldNames(wants)) : nothingHeld);
    });
  }

  interface Following {
    readonly near: Set<string>; readonly active: Map<string, Set<string>>; readonly faults: Record<string, string>; readonly blaming: Set<string>;
    readonly pending: Set<string>; readonly source?: State["observed"];
  }
  class Changes extends Set<string> {
    notified = false;
    override add(id: string) {
      this.notified = true;
      return super.add(id);
    }
    watch(id: string) { super.add(id); }
  }
  let audience: readonly string[] = [], following: Following | undefined;

  function drawPictures(visible: readonly string[], whole: boolean | undefined) {
    const { samples, previews = samples, observed = previews } = graph.live.state;
    pictures.sweep();
    const count = Math.max(1, visible.filter(id => graph.live.plan.get(id)?.media.looks).length);
    each(visible, id => {
      const step = graph.live.plan.get(id), wants = wantsOf(step, whole);
      if (!step || !wants.size && !step.media.looks && !pictures.rows.has(id)) return;
      const root = observed.get(id), sample = glimpse(step, root, wants), old = sent.rows.get(id);
      if (!sample) return;
      const known = old?.wants === wants.size && old.apart === (apartIn(id)?.get(id)?.size ?? 0) ? old : null, names = heldNames(wants), { looks } = step.media;
      const held = !looks && names?.length === 0 ? nothingHeld : memoryOf(step, sample);
      for (const name in looks) if (typeof held[name] !== "function") delete looks[name];
      if (root && (!sample.error || step.spread.length)) for (const name of names ?? Object.keys(held)) if (typeof held[name] === "function") lookAt(step, root, sample, held, name, { wait: whole, count });
      const memory = heldBy(step, held, names);
      if (known && !pictures.late(id) && known.inputs === sample.inputs && known.value === sample.value && sameParts(known.memory, memory)) return;
      follow(id, whole, wants, sample, memory);
      for (const [side, ports, before] of [["inputs.", sample.inputs, known?.inputs], ["outputs.", sample.value, known?.value]] as const)
        for (const port in ports) if (ports[port] !== before?.[port] && reads(id, wants, side + port, ports[port])) pictures.find(ports[port], mold);
    });
    pictures.flush();
    tidy(graph.live, graph.live.state);
  }

  function carried({ from, to, late }: NonNullable<Request["inspect"]>, samples: ReadonlyMap<string, Seen>) {
    const { plan, state } = graph.live, step = plan.get(to.node);
    const value = late ? state.late.get(from.node)?.[from.port] ?? null : samples.get(from.node)?.value?.[from.port];
    const [given, taken] = [value, step ? arriving(step, to.port, value) : value].map(value => wireValue(value, plan.get(from.node)?.outputs[from.port]));
    return taken === given ? given : `${given} → ${taken}`;
  }

  const offered = new Map<number, Offered>(), pressed = new Map<string, number>();
  let latest = 0;
  function previewSnapshot({checks, visible, again, asks, later, inspect, channels, layout, picks, fresh, last, whole, first, released}: Request) {
    const { state, plan } = graph.live, source = state.observed ?? state.previews, samples = source ?? state.samples;
    for (const key of released) offered.delete(key);
    if (visible) audience = visible;
    if (fresh) {
      sent.rows.clear();
      sent.texts.clear();
      sent.flowing = null;
    }
    sent.serial = Math.max(sent.serial, last);
    api.readWarnings();
    if (!again || !following || state.changed !== following.pending || source !== following.source) following = undefined;
    const near = following?.near ?? new Set(audience), active = following?.active ?? new Map<string, Set<string>>();
    const faults: Record<string, string> = following?.faults ?? Object.create(null), blaming = following?.blaming ?? new Set<string>();
    const repaint = new Set(again), skipped = new Set(later), pending = state.changed = new Changes();
    learn(asks);
    items.pick(picks);
    let steps: readonly Step[], now: readonly string[];
    if (following) {
      for (const [id] of asks) repaint.add(id);
      const selected = following.pending, visits: Step[] = [], ids: string[] = [];
      for (const id of repaint) selected.add(id);
      const visit = (id: string) => {
        if (!active.has(id)) return;
        visits.push(plan.get(id)!);
        if (near.has(id) && !skipped.has(id)) ids.push(id);
      };
      for (const id of selected) visit(id);
      drawPictures(ids, whole);
      for (const id of pending) if (!selected.has(id)) visit(id);
      steps = visits;
      now = ids;
    } else {
      const ids = inspect ? [...audience, inspect.from.node] : audience;
      steps = layout ? [] : checks ? [...new Set([...ids, ...checks])].map(id => plan.get(id)).filter(step => step !== undefined) : graph.live.demand(ids);
      now = skipped.size ? audience.filter(id => !skipped.has(id)) : audience;
      drawPictures(now, whole);
    }
    const delivered: string[] | undefined = following && [];
    let flow = !following && !layout;
    for (const step of steps) {
      const { id } = step, sample = samples.get(id), value = sample?.value;
      const views = near.has(id) ? pictures.shownIn(id) : undefined;
      if (views?.blames.length) blaming.add(id);
      else blaming.delete(id);
      const error = views ? complaintOf(step, sample, views) : sample?.error ?? faultOf(id);
      if (error) faults[id] = error;
      else delete faults[id];
      if (error || step.media.looks || step.spread.length || step.timeout || sample?.late || sample?.passing) pending.watch(id);
      const ports = active.get(id) ?? new Set<string>();
      for (const port in step.outputs) {
        const open = value?.[port] != null;
        if (ports.has(port) === open) continue;
        if (open) ports.add(port);
        else ports.delete(port);
        flow = true;
      }
      if (!following) active.set(id, ports);
    }
    const errors = blaming.size ? Object.assign(Object.create(null), faults) : faults;
    for (const id of blaming) for (const { by, error } of pictures.shownIn(id).blames)
      if (by && error && (!near.has(by) || !pictures.shownIn(by).list.some(view => "error" in view && view.error))) errors[by] ??= error;
    const flowing: string[] = [];
    if (flow) for (const [id, ports] of active) for (const port of ports) flowing.push(id, port);
    const { flowing: prior } = sent, steady = !flow || prior?.length === flowing.length && flowing.every((name, i) => name === prior[i]);
    const next = new Map<string, Sent>(), rows: string[] = [], media = new Map<number, Lent>();
    const lend = (part: unknown, uses: Set<number>, describe: (parts: Set<number>) => Lent) => {
      const known = (typeof part === "string" ? sent.texts : sent.numbers) as Map<unknown, Loan>;
      let entry = known.get(part);
      if (!entry || !sent.rows.held.has(entry.number) && !media.has(entry.number)) {
        const parts = new Set<number>(), data = describe(parts);
        known.set(part, entry = { number: ++sent.serial, parts });
        media.set(entry.number, data);
      }
      uses.add(entry.number);
      for (const number of entry.parts) uses.add(number);
      return entry.number;
    };
    const lendWhole = (item: unknown, uses: Set<number>) => lend(item, uses, parts => {
      const body = typeof item === "string" ? item : thinned(item as Results, parts, !sent.met.has(item as object));
      return [null, body, body === item && pictures.find(item) < BRIEFLY];
    });
    const thinned = (item: Results, uses: Set<number>, fresh = true): unknown => {
      if (pictures.isSolid(item)) return item;
      let copy: Record<string, unknown> | undefined;
      const keys: Iterable<string | number> = Array.isArray(item) ? item.keys() : Object.keys(item);
      for (const key of keys) {
        const part = item[key];
        if (part === null || typeof part !== "object" || !pictures.isHeavy(part)) continue;
        const again = sent.numbers.has(part) || ports.has(part) || fresh && sent.met.has(part);
        const next = again ? BigInt(lendWhole(part, uses)) : pictures.isSolid(part) ? part : thinned(part as Results, uses, fresh);
        if (!again) sent.met.add(part);
        if (next !== part) (copy ??= (Array.isArray(item) ? item.slice() : { ...item }) as Record<string, unknown>)[key] = next;
      }
      return copy ?? item;
    };
    const light = (group: Results | null | undefined) => {
      for (const key in group) if (group[key] === undefined || !pictures.isLight(group[key])) return false;
      return true;
    };
    let late = false, ports = new Set<unknown>();
    let ticket = first;
    for (const id of now) {
      const old = sent.rows.get(id), step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = glimpse(step, samples.get(id), wants), apart = apartIn(id)?.get(id)?.size ?? 0;
      const diagram = step?.spread.length ? undefined : sample?.diagram;
      const inputs = sample?.inputs, value = sample?.value ?? null;
      const { item, all, counts, busy = works(step, sample) } = sample ?? {};
      const location = sample?.place;
      const place = Array.isArray(location) && location.length === 2 && location.every(n => Number.isSafeInteger(n) && n > 0) ? location : undefined;
      const held = step && sample ? memoryOf(step, sample) : nothingHeld;
      const views = pictures.shownIn(id), memory = step && sample ? heldBy(step, held, heldNames(wants)) : nothingHeld, looks = looksOf(step, sample);
      const error = step ? complaintOf(step, sample, views) ?? looks.find(({ fault }) => fault)?.fault ?? views.fault ?? null : null, waits = !!(sample?.late || looks.some(({ waits }) => waits));
      if (views.late || views.fault || views.blames.length || waits || busy || looks.length) pending.watch(id);
      late ||= views.late || looks.some(({ late }) => late) || busy && !step?.def.background;
      const same = old && old.looks.length === views.list.length && old.looks.every((view, i) => view === views.list[i]) &&
          old.wants === wants.size && old.apart === apart && old.busy === busy &&
          sameParts(old.memory, memory) && old.error === error && old.waits === waits && sameValue(old.item, item) && sameValue(old.inputs, inputs) &&
          sameValue(old.value, value) && sameValue(old.all, all) && sameValue(old.counts, counts) && sameValue(old.diagram, diagram) && sameValue(old.place, place);
      if (same) {
        Object.assign(old, { inputs, value, all });
        if (delivered && !repaint.has(id)) continue;
      }
      delivered?.push(id);
      if (step) offered.set(ticket, { step, sample, clock: api.groups.clock(step.entry.owner), memory: memory === nothingHeld ? held : { ...held, ...memory } });
      ticket++;
      if (same) continue;
      const status = counts || diagram || place ? [busy, item, error, waits, { counts, diagram, place }] : [busy, item, error, waits];
      if (light(inputs) && light(value) && light(memory) && (!all || light(all.inputs) && light(all.outputs) && light(all.memory))) {
        rows.push(JSON.stringify([id, [inputs, value, all, memory, ...status], [], true]));
        next.set(id, { inputs, value, memory, wants: wants.size, apart, busy, item, all, counts, diagram, place, error, waits, media: [], looks: views.list });
        continue;
      }
      const numbers = new Set<number>(), groups: readonly unknown[] = [inputs ?? null, value, all?.inputs, all?.outputs, all?.memory], parts: readonly unknown[] = [inputs ?? null, value, all, memory];
      ports = new Set(groups.flatMap(group => Object.values(group ?? {})));
      const lent = (part: unknown, ...how: Lent) => lend(part, numbers, () => how);
      let read = false, pixels = false, columns = false;
      const named = new WeakSet<object>();
      const text = JSON.stringify(parts, function (this: unknown, key: string, item: unknown) {
        if (this === inputs || this === value || this === all?.inputs || this === all?.outputs) {
          const name = (this === inputs || this === all?.inputs ? "inputs." : "outputs.") + key;
          [read, pixels, columns] = [reads(id, wants, name, item), wants.has(name + " pixels"), wants.has(name + " columns")];
        } else if (this === memory || this === all?.memory) {
          [read, pixels, columns] = [true, wants.has(HELD + key + " pixels"), wants.has(HELD + key + " columns")];
          if (item === undefined) return "\0?";
        }
        const pair = named.has(this as object);
        if (pair && key === "0") return "\0+";
        if (typeof item === "string" && item.startsWith("\0")) return "\0" + item;
        const extra = lists.extraOf(item);
        if (extra && !(pair && key === "1")) {
          const parts = [null, item, extra];
          named.add(parts);
          return parts;
        }
        item = lists.solid(item);
        const list = posted(item);
        if (list) {
          const before = this === inputs ? old?.inputs : this === value ? old?.value : null, last = posted(before?.[key] ?? null), ago = last ? last.columns : [];
          return "\0{" + JSON.stringify({ ...list, columns: list.columns.map((each, i) => {
            const column = each as Strip, known = ago[i] && sent.numbers.get(ago[i]);
            if (lists.isFar(column) && !read) return lent(lists.tokenOf(column), false, null);
            if (known && lists.same(column, ago[i] as Strip)) sent.numbers.set(column, known);
            return lend(column, numbers, parts => [false, Array.isArray(column) && !spelled.has(column) ? thinned(column as unknown as Results, parts) : column]);
          }) }).slice(1);
        }
        if (key !== "" && item !== all && item !== memory && !groups.includes(item) && pictures.isHeavy(item)) {
          const { pieces } = written.get(item as object) ?? {};
          if (pieces) return "\0[" + pieces.map(piece => lent(piece, null, piece, false)) + "]";
          if (!inPieces(item)) return "\0" + lendWhole(item, numbers);
        }
        if (!bulk(item)) return item;
        const picture = isPicture(item) ? item : !columns && models.get(item);
        if (!picture) return "\0" + lent(read ? item : buffers.get(item as Mesh), item as Mesh, read, undefined, pixels);
        const part = read ? views.parts.get(picture) ?? pictures.blank(picture) : pictures.blank(pictures.known(picture) ?? picture, UNREAD);
        return "\0" + lent(part, part, picture === item ? read : item, undefined, pixels);
      }).slice(0, -1) + "," + JSON.stringify(status).slice(1);
      const used = [...numbers];
      rows.push("[" + JSON.stringify(id) + "," + text + "," + JSON.stringify(used) + ",false]");
      next.set(id, { inputs, value, memory, wants: wants.size, apart, busy, item, all, counts, diagram, place, error, waits, media: used, looks: views.list });
    }
    if (delivered) for (const id of skipped) if (near.has(id)) delivered.push(id);
    latest = ticket - 1;
    const blocks: ArrayBufferView[] = [], counts: (readonly [count: number, view: boolean])[] = [];
    const contents: (readonly [number: number, data: Medium])[] = [], owed = new Set<number>();
    each([...media], ([number, [item, read, words, pixels]]) => {
      const first = blocks.length;
      const data = mediaData(a => blocks.push(a) - 1 - first, item, read, words), picture = textured(data[0]);
      if (!picture && data[3]) owed.add(number);
      counts.push([blocks.length - first, picture && !pixels]);
      contents.push([number, data]);
    });
    api.readWarnings();
    const json = '{"rows":[' + rows.join() + "]," +
      JSON.stringify({
        selected: delivered, media: contents, blocks: counts,
        clock: { ...state.clock, groups: api.groups.moments() }, errors,
        sample: inspect ? carried(inspect, samples) : undefined,
        channels: Object.fromEntries(channels.map(name => {
          const value = api.radio.sample(name);
          return [name, value == null ? undefined : wireValue(value)];
        })),
        flowing: steady ? undefined : flowing, late: late || owed.size > 0 || pending.notified || state.changed !== pending,
      }).slice(1);
    for (const [id, row] of next) {
      if (row.media.some(number => owed.has(number))) {
        pending.add(id);
        sent.rows.delete(id);
      } else sent.rows.set(id, row);
    }
    if (next.size) sweepTexts();
    if (!steady) sent.flowing = flowing;
    following = !whole && !layout && !checks && state.changed === pending ? { near, active, faults, blaming, pending, source } : undefined;
    if (!following) state.changed = undefined;
    return blocks.length ? { json, blocks } : json;
  }

  const unmet = new Set<string>(), shown = {
    rows: new Rows<{ readonly cache?: Seen; readonly media: readonly number[] }>(), media: new Map<number, unknown>(), lists: new Map<string, readonly [numbers: readonly number[], list: unknown]>(), displays: new Map<string, Shown>(),
    parts: new Map<unknown, number>(), counts: new Map<number, { readonly content: unknown; readonly used: readonly number[]; count: number }>(), dropped: [] as number[], serial: 0,
  };

  function release(used: readonly number[]) {
    for (const part of used) {
      const entry = shown.counts.get(part);
      if (!entry || --entry.count) continue;
      shown.counts.delete(part);
      shown.parts.delete(entry.content);
      shown.dropped.push(part);
      release(entry.used);
    }
  }

  function sweepTexts() {
    for (const [text, { number }] of sent.texts) if (!sent.rows.held.has(number)) sent.texts.delete(text);
  }

  function forgetRows(next: Plan) {
    following = undefined;
    const { plan } = graph.live, stays = (id: string) => next.has(id) && next.get(id)?.kind === plan.get(id)?.kind;
    for (const { rows } of [sent, shown]) for (const id of rows.keys()) if (!stays(id)) rows.delete(id);
    sweepTexts();
    sweepMedia();
    for (const [key, { step }] of offered) if (!stays(step.id)) offered.delete(key);
    for (const held of [grabbed, pulls]) for (const [key, { id }] of held) if (!stays(id)) held.delete(key);
    for (const id of plan.keys()) if (!stays(id)) apartIn(id)?.delete(id);
    for (const id of pictures.rows.keys()) if (!stays(id)) pictures.leave(id);
    pictures.sweep();
    for (const id of pressed.keys()) if (!stays(id)) pressed.delete(id);
    for (const [id, { used }] of shown.displays) {
      if (stays(id)) continue;
      shown.displays.delete(id);
      release(used);
    }
  }

  const texts = new WeakMap<Body, Told>(), LOOKS = new Set(["style", "hover", "active", "armed", "shut", "image"]);
  function tell(item: Body, was: Body | undefined, sheet: Sheet): Told {
    const known = texts.get(item);
    if (known && (sheet.lives(known.number) || known.used.every(sheet.lives))) return known;
    const old = was && texts.get(was), used: number[] = [], looks: Record<string, Written> = Object.create(null);
    const part = (now: unknown, last: unknown, before?: Written, told = now): Written => {
      if (last !== undefined && now !== last) return JSON.stringify(told);
      const number = typeof before === "number" && sheet.lives(before) ? before : sheet.number(JSON.stringify(told));
      used.push(number);
      return number;
    };
    let text = "", commands: readonly Written[] | undefined;
    for (const key in item) {
      const value = item[key];
      let piece: Written;
      if (key === "children") piece = "[" + item.children!.map((child, i) => write(child, was?.children?.[i], sheet, used)).join() + "]";
      else if (key === "canvas") {
        const { commands: all, ...size } = item.canvas!;
        commands = all.map((command, i) => part(command, was?.canvas?.commands[i], old?.commands?.[i]));
        piece = JSON.stringify({ ...size, commands: 0 }).slice(0, -2) + "[" + commands.join() + "]}";
      } else if (!LOOKS.has(key)) piece = JSON.stringify(value);
      else {
        let told = value;
        if (key === "image" && item.image!.pixels instanceof Print) {
          const pixels = sheet.number(item.image!.pixels);
          used.push(pixels);
          told = { ...item.image, pixels };
        }
        piece = looks[key] = part(value, was?.[key], old?.looks[key], told);
      }
      text += (text && ",") + '"' + key + '":' + piece;
    }
    const told = { text: "{" + text + "}", used, looks, commands };
    texts.set(item, told);
    return told;
  }

  function write(item: Body, was: Body | undefined, sheet: Sheet, used: number[], top = false): Written {
    const told = tell(item, was, sheet);
    if (!sheet.lives(told.number)) {
      if (was && (top || item !== was)) {
        used.push(...told.used);
        return told.text;
      }
      told.number = sheet.number(told.text, told.used);
    }
    used.push(told.number!);
    return told.number!;
  }

  function writeDisplay({ card, popup, lines, ...more }: Described, before: Looks | undefined, sheet: Sheet, layout?: Drawing) {
    const surface = ({ root, face, ...size }: Card, was?: Card, moving?: Drawing) => {
      const text = JSON.stringify({ ...size, root: 0 }).slice(0, -2) + write(root, was?.root, sheet, sheet.used, true);
      if (!face) return text + "}";
      const update = moving?.update, body = write(update?.base ?? face, moving?.refresh ? undefined : was?.face, sheet, sheet.used, true);
      return text + ',"face":' + (update ? JSON.stringify([body, ...update.values]) : body) + "}";
    };
    const parts = [JSON.stringify(more).slice(1, -1)];
    if (card) parts.push('"card":' + surface(card, before?.card, layout));
    if (popup) parts.push('"popup":{"name":' + JSON.stringify(popup.name) + (popup.surface ? ',"surface":' + surface(popup.surface, before?.surface) : "") + "}");
    if (lines) parts.push('"lines":[' + lines.map(({ surface: own, ...line }, i) => JSON.stringify({ ...line, surface: 0 }).slice(0, -2) + surface(own, before?.lines?.[i]?.surface) + "}").join() + "]");
    return "{" + parts.filter(Boolean).join() + "}";
  }

  let serial = 0;
  function offeredHands(step: Step, name: string, screen: Screen | null) {
    const key = Number(name.slice(name.lastIndexOf(" ") + 1)), face = offered.get(key);
    if (!screen || !face || face.step.id !== step.id) return;
    const { clock, sample } = face, again = key <= (pressed.get(step.id) ?? 0);
    const basis: Step = { ...(again ? step : face.step), layout: undefined, clockTick: undefined };
    const { state } = graph.live, current = again && !api.groups.away(step.entry.owner) && api.groups.clock(step.entry.owner).tick === clock.tick ? seen(step, (state.observed ?? state.samples).get(step.id), everything) : undefined;
    const cache = sample && {
      ...sample, memory: current ? memoryOf(step, current) : face.memory,
      inputs: again ? localValues(sample.inputs ?? {}, step.locals, step.wired) : sample.inputs,
      value: current?.value ?? sample.value,
    };
    const { now, still, windows, pulled, opened, asked } = screen;
    describe(basis, cache, clock, { now, still, moving: false }, windows ?? undefined, pulled, opened, asked ?? undefined, key);
    return basis.layout && { clock, cache, hands: basis.layout.hands };
  }
  function offeredHand(step: Step, name: string, screen: Screen | null) {
    const face = offeredHands(step, name, screen), sets = face?.hands.get(name);
    return face && sets && { clock: face.clock, cache: face.cache, sets };
  }
  const pathOf = (path: string) => toolkit.readPath(path).map(part => /^(0|[1-9]\d*)$/.test(part) ? Number(part) : part);
  function heldHand(step: Step, name: string, { cache, clock }: { cache: Seen; clock: Clock }) {
    const layout = step.layout, sets = layout?.hands.get(name.slice(0, name.lastIndexOf(" ") + 1) + layout.serial);
    if (!sets || !Object.keys(sets).length || Reflect.has(sets, Symbol.for("gemma.play"))) fail(step.id, "no matching control");
    return { sets, cache, clock };
  }
  function handed(step: Step, name: string, values: Hand, screen: Screen | null, ahead?: { cache: Seen; clock: Clock }) {
    const { id, groups, wired } = step, { begin, gesture, x, y, dx, dy, fine, zoom, shift = false, held = true, text, pixels, rules } = values, pulling = gesture === "drag", grip = id + " " + name;
    let own = pulls.get(grip);
    if (begin || !pulling || !own) {
      const face = ahead ? heldHand(step, name, ahead) : offeredHand(step, name, screen);
      if (!face) return {};
      own = { id, ...face, start: step.config, from: { x, y }, grown: {}, base: own?.number };
      if (pulling) pulls.set(grip, own);
    }
    if (!pulling || !held) pulls.delete(grip);
    const value = rules?.words ? toolkit.editedWords({ ...values, start: own.start, config: own.start })
      : rules ? own.number = toolkit.editedNumber({ ...values, config: {}, start: {}, path: "", rules: { from: own.base, ...rules } }) : text;
    const cell = typeof values.path === "string" && values.path && { [Symbol.for("gemma.cell")]: freezeTree({ path: pathOf(values.path), gesture, text: value ?? "" }) };
    const picked = Array.isArray(values.exact) && { [Symbol.for("gemma.picked")]: values.exact };
    const event = freezeTree({ x, y, dx, dy, from: own.from, held, shift, ...picked, ...(value !== undefined || pixels !== undefined) && { value }, ...cell }), sets = Object.entries(own.sets), updates: Record<string, unknown> = Object.create(null);
    const play = Symbol.for("gemma.play"), act = Reflect.get(own.sets, play);
    if (act !== undefined) Reflect.set(updates, play, typeof act === "function" ? act(event) : act);
    else if (!sets.length && step.def.background) background.again(step.id);
    clocks.enter(own.clock);
    handNow = { fine, zoom };
    try {
      for (const [key, set] of sets) {
        const group = Object.hasOwn(groups, key) ? groups[key] : undefined;
        const last = group?.members.at(-1), place = group ? own.grown[key] ??= key + (last === undefined ? 0 : Number(last.slice(key.length)) + 1) : key;
        if (wired.has(place)) continue;
        const asks = typeof set === "function", given: unknown = asks ? within(step, () => set(event)) : set;
        if ((asks || group) && given === undefined) continue;
        const kind = step.slots[place]?.kind ?? group?.shape ?? fail("display", "unknown name " + place);
        const next = given === undefined ? undefined : limited(kind, snapshot(given, key));
        if (next === undefined || !sameValue(next, savedValue(step, place))) updates[place] = next;
      }
    } finally {
      handNow = undefined;
    }
    return updates;
  }

  const AIMS = 200;
  function aim(step: Step, key: string, { to, handles, zoom, beyond }: Aim, screen: Screen | null) {
    const { kind } = step.slots[key] ?? fail("action", "unknown setting " + key), held = savedValue(step, key), until = clocks.wall() + AIMS, late = () => clocks.wall() > until;
    let goal: unknown;
    try {
      goal = to === null && kind.optional ? null : api.checkedValue(kind.optional ?? kind, to, key, "input");
      if (goal !== null && gap(limited(kind, goal), goal)) return { refused: "That value is outside the control's limits." };
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      return { refused: trace(error).split("\n")[0] };
    }
    if (!handles.length) return { goal, was: 0 };
    const tinted = (value: unknown) => {
      if (!Array.isArray(value) || !api.colored(kind)) return value;
      const { hue, saturation, value: bright } = shades.split(value as unknown as Color), turn = 2 * Math.PI * hue;
      return [saturation * Math.cos(turn), saturation * Math.sin(turn), bright, value[3] ?? 1];
    };
    const wish = tinted(goal), was = gap(held, goal) && gap(tinted(held), wish), named = handles.find(({ name }) => name), face = named && offeredHands(step, named.name!, screen);
    let best: Reached & { readonly at: number } | undefined;
    for (const [at, handle] of handles.entries()) {
      const { name, drags, path = "", rules, scrubs, size, action, data } = handle, sets = name === undefined ? undefined : face?.hands.get(name);
      if (name !== undefined && !Object.hasOwn(sets ?? {}, key)) continue;
      const others = typeof held !== "number" ? [] : Object.keys(sets ?? {}).filter(own => own !== key && Object.hasOwn(step.slots, own) && !step.wired.has(own) && typeof savedValue(step, own) === "number");
      const measured = (value: unknown) => gap(value, goal) && gap(tinted(value), wish);
      const attempt = ({ press, way, fine }: Drag) => {
        const slow = fine.some(Boolean), by = slow ? 0.1 : 1, [dx, dy] = way.map((way, side) => way + by * fine[side]), [x, y] = press.map((from, side) => from + way[side] + fine[side]);
        const slid = () => {
          const share = (x: number) => Math.min(1, Math.max(0, x / size[0]));
          if (!scrubs) return { at: share(press[0] + dx), press: share(press[0]) };
          const far = [x - press[0], y - press[1]].map(Math.abs), side = far[0] > far[1] ? 1 : 0, at = [x, y][side];
          if (1.5 * far[side] > far[1 - side] || at < -beyond || at > size[side] + beyond) throw RangeError();
          return { pixels: Math.round((side ? dx : -dy) * zoom / by) * by };
        };
        const made = (key: string): unknown => {
          const { kind } = step.slots[key], own = savedValue(step, key);
          if (action) {
            const config = partly(step, key), at = press.map((from, side) => Math.min(size[side], Math.max(0, from + [dx, dy][side])));
            const event = { gesture: "drag", x: at[0], y: at[1], dx, dy, zoom, fine: by, shift: slow, data, config, start: config, from: { x: press[0], y: press[1] } };
            const handler = built(action) || fail("action", "unknown action " + action), { [key]: next = own } = handler(Object.freeze({ ...event, ...toolkit.hand(event) })) as Config;
            return limited(kind, snapshot(next, key));
          }
          if (!sets) {
            const start = partly(step, key);
            return limited(kind, snapshot(toolkit.editSetting({ config: start, start, binding: key, path, rules, gesture: "drag", ...slid(), fine: by, first: step.slots[key].value, kind })[key], key));
          }
          const set = sets[key];
          const told = (held: boolean): unknown => typeof set === "function" ? set(freezeTree({ x, y, dx, dy, from: { x: press[0], y: press[1] }, held, shift: slow })) : set;
          const last = drags ? told(false) : undefined, given = last === undefined ? told(true) : last;
          return given === undefined ? own : limited(kind, snapshot(given, key));
        };
        handNow = { fine: by, zoom };
        try {
          return within(step, () => ({ off: measured(made(key)), spill: others.reduce((sum, other) => sum + gap(made(other), savedValue(step, other)), 0) }));
        } catch {
          return { off: Infinity, spill: 0 };
        } finally {
          handNow = undefined;
        }
      };
      if (face) clocks.enter(face.clock);
      const found = reach(attempt, handle, was, late);
      if (found && (!best || cost(found) < cost(best))) best = { ...found, at };
      if ((best && !cost(best)) || late()) break;
    }
    return { goal, was, best: best && Number.isFinite(best.off) ? best : undefined };
  }

  function partly(step: Step, key = ""): Config {
    const first = step.config[key], held = savedValue(step, key);
    if (held === first || !Array.isArray(first) || !Array.isArray(held)) return step.config;
    return { ...step.config, [key]: first.map((part, i) => typeof held[i] === typeof part ? held[i] : part) };
  }

  const AGAIN = "$gemma.again", EDIT = "$gemma.edit", built = (name: string) => Object.hasOwn(toolkit.settingActions, name) && toolkit.settingActions[name];

  function uiAction(step: Step, name: string, values: Hand | null, screen: Screen | null) {
    let updates = name.startsWith("$gemma.hand ") ? handed(step, name, values ?? {}, screen)
      : act(step, name, values, api.groups.clock(step.entry.owner));
    const key = values?.binding, exact = values?.exact;
    if (name === EDIT && key && Array.isArray(exact) && api.colored(step.slots[key].kind) && !step.wired.has(key)) {
      const color = updates[key] ?? savedValue(step, key);
      if (Array.isArray(color) && color.length === exact.length && color.every((part, i) => Math.abs(part - exact[i]) <= 0.5 / 255)) {
        updates = { ...updates, [key]: exact };
      }
    }
    if (Object.keys(updates).length) pressed.set(step.id, latest);
    return updates;
  }

  function act(step: Step, name: string, values: Hand | null | undefined, clock: Clock): Config {
    const { id } = step;
    if (name === AGAIN && step.def.background) {
      background.again(id);
      return {};
    }
    const edit = name === EDIT, handler: false | ((event: object) => unknown) = edit ? toolkit.editSetting : built(name);
    if (!handler) fail("action", "unknown action " + name);
    clocks.enter(clock);
    const { begin, gesture, x, y, dx = 0, dy = 0 } = values ?? {}, config = edit ? partly(step, values?.binding) : step.config;
    const grip = JSON.stringify([id, name, values?.binding, values?.path, values?.data]);
    let own = grabbed.get(grip);
    if (begin || gesture !== "drag" || !own) {
      const start: Record<string, unknown> = { ...config };
      own = { id, settings: step.config, start: Object.freeze(start), from: { x, y }, dx, dy, touched: new Set() };
      if (gesture === "drag") grabbed.set(grip, own);
      else grabbed.delete(grip);
    }
    const { start, touched } = own;
    const slot = edit && step.slots[values?.binding ?? ""];
    const event: Hand = { ...values, config, start, ...slot && { first: slot.value, kind: slot.kind } };
    if (!edit) {
      if (event.rules?.words) event.text = toolkit.editedWords(event);
      else if (event.rules && ["type", "drag"].includes(event.gesture ?? "")) event.value = toolkit.editedNumber(event);
      if (event.path !== undefined) event.path = pathOf(event.path as string);
      Object.assign(event, { from: own.from, dx: dx - own.dx, dy: dy - own.dy });
      Object.assign(event, toolkit.hand(event));
    }
    Object.values(event).forEach(freezeTree);
    const updates = mapRecord(within(step, () => handler(Object.freeze(event))) as Config, "action", snapshot);
    if (!edit && (Object.keys(updates).length || !event.dx && !event.dy)) for (const key of touched) if (!Object.hasOwn(updates, key)) updates[key] = own.settings[key];
    for (const key of Object.keys(updates)) {
      if (!Object.hasOwn(step.config, key)) fail("action", "unknown setting " + key);
      const value = updates[key] = limited(step.slots[key].kind, updates[key]);
      if (step.wired.has(key) && step.fields.has(key) || sameValue(value, savedValue(step, key))) delete updates[key];
      else touched.add(key);
    }
    return updates;
  }

  const BRIEF = 50;
  let taken: Step | undefined, held: Step | undefined, foresees = false;
  function steer(id: string, { begin, steps }: Ahead, clock: Clock) {
    const { cache } = shown.rows.get(id) ?? {};
    if (begin) {
      letGo();
      [taken, foresees] = [graph.live.plan.get(id), true];
      held = taken;
    }
    if (held?.id !== id || !cache) fail(id, "no sample to draw the control from");
    const { inputs = {} } = cache;
    let step = held;
    for (const [name, event] of steps) {
      const changes = name === null ? event : name.startsWith("$gemma.hand ") ? handed(step, name, event, null, { cache, clock }) : act(step, name, event, clock);
      const { displayTimeout, past } = step, next = withSettings(step, changes) ?? fail(id, "the setting changes its ports");
      if (next !== step && step !== taken) Object.assign(next, { displayTimeout, past });
      held = step = next;
    }
    return { step, cache: Object.freeze({ ...cache, inputs: { ...step.settings, ...localValues(inputs, step.locals, step.wired) } }) };
  }

  function foresee({ step, cache }: ReturnType<typeof steer>, clock: Clock): ReturnType<typeof steer> {
    const { alone } = step;
    if (!foresees || !alone || step.run === graph.live.plan.get(step.id)?.run || cache.all || cache.error || pictures.isCarrier(step)) return { step, cache };
    const draft: Draft = {};
    enter(step, undefined, { clock });
    clocks.enter(clock);
    try {
      const value = Object.freeze(watch.limit(() => alone(cache.inputs ?? {}, null, draft) as Results, BRIEF)), told = draft.state as Results | null;
      if (step.media.remembers) return { step, cache };
      const memory = Object.freeze(Object.fromEntries(Object.entries(cache.memory ?? {}).map(([name, was]) => [name, told?.[name] === undefined || typeof told[name] === "function" ? was : told[name]])));
      return { step, cache: Object.freeze({ ...cache, value, memory }) };
    } catch (error) {
      foresees = !tookTooLong(error);
      return { step, cache };
    } finally {
      clocks.leave();
      leave(null);
    }
  }

  function withSettings(step: Step, updates: Config): Step | null {
    if (Object.entries(updates).every(([key, value]) => sameValue(savedValue(step, key), value))) return step;
    const { id, kind, entry, def, types } = step, { connected } = def, spec = entry.interface, rows = Object.values(spec.groups).flatMap(({ members }) => members), saved = { ...step.config, ...updates };
    function facing(saved: Config) {
      const { wants, unused, stray, values, facts: { def: { names } } } = declared(def, saved, [...connected, ...rows], types);
      return { wants, unused, stray, names, outputs: resolveOutputs(def, values, types, names).outputs };
    }
    if (!sameValue(facing(step.config), facing(saved))) return null;
    const { config, locals, roles, unused, labels, refused } = resolveInputs(kind, saved, connected, rows, types);
    const kept = Object.entries(refusedBy(step)).filter(([key]) => !Object.hasOwn(updates, key));
    const next: Entry = { ...entry, signature: undefined, interface: { ...spec, config, locals, roles, unused, refused: { ...Object.fromEntries(kept), ...refused }, labels: { ...spec.labels, ...labels } } };
    return buildPlan([id], [next], { plan: new Map([[id, step]]) }).get(id) ?? step;
  }

  function joined(text: string) {
    let known = shown.lists.get(text);
    if (!known) {
      const read = JSON.parse(text), numbers: readonly number[] = read.columns ?? read, parts = numbers.map(number => shown.media.get(number));
      shown.lists.set(text, known = [numbers, read.columns ? unposted({ ...read, columns: parts }, parts as Strip[]) : Object.freeze(parts.flat())]);
    }
    return known[1];
  }

  function stays(now: unknown, was: unknown): unknown {
    if (now === was || !now || !was || typeof now !== "object" || typeof was !== "object" || Object.isFrozen(now)) return now;
    const kind = Object.getPrototypeOf(now), before = Object.keys(was), [next, last] = [now, was] as Record<string, unknown>[];
    if (kind !== Object.getPrototypeOf(was) || kind !== null && kind !== Object.prototype && kind !== Array.prototype) return now;
    if (Array.isArray(now) && Array.isArray(was) && now.length !== was.length) return now;
    let same = true, count = 0;
    for (const key of Object.keys(next)) {
      const item = next[key] = stays(next[key], last[key]);
      if (key !== before[count++] || item !== last[key]) same = false;
    }
    return same && count === before.length ? was : now;
  }

  const lentPart = (number: unknown) => shown.media.get(Number(number));

  function offer(ticket: number, rows: Painting["rows"], media: Painting["media"], blocks: readonly Uint8Array<ArrayBuffer>[] = []) {
    const face = offered.get(ticket);
    if (!face || face.step.id !== rows[0][0] || !api.groups.away(face.step.entry.owner)) return;
    receiveRows(rows, media, blocks);
    const sample = shown.rows.get(face.step.id)?.cache;
    offered.set(ticket, { ...face, sample, memory: sample?.memory ?? nothingHeld });
    shown.rows.clear();
    shown.media.clear();
    shown.lists.clear();
  }

  function receiveRows(rows: Painting["rows"], media: Painting["media"], blocks: readonly Uint8Array<ArrayBuffer>[]) {
    for (const [number, [handle, data, height, rgba, model], first] of media) {
      const bytes = (s: number) => blocks[first + s], unread = height === UNREAD, lacks = (path: string, item: object): never => {
        if (unread) pictures.want(item);
        if (rgba || unread) throw pictures.card.trouble("late");
        fail(path, String(height));
      };
      const floats = (s: number) => new Float32Array(bytes(s).buffer);
      if (handle === null) {
        shown.media.set(number, data === null ? freezeTree(height) : settle(deserialize(bytes(data)), lentPart));
        continue;
      }
      if (handle === false) {
        shown.media.set(number, data === null ? lists.register({ read() { return lacks("points", this); } })
          : height ? settleAll(deserialize(bytes(data)), lentPart) : new Float64Array(bytes(data).buffer));
        continue;
      }
      if (textured(handle)) {
        const seen = data as Exclude<typeof data, Table<number>>, samples = seen && first !== null ? pictures.samplesOf(seen[2], bytes(seen[3])) : null;
        const old = shown.media.get(number) as Picture | Mesh | undefined, known = old && (isPicture(old) ? old : models.get(old));
        if (known) {
          const { view } = buffers.get(known) as unknown as Glimpse;
          if (view) Object.assign(view, { data: samples });
          continue;
        }
        const item = formed({ ...handle, resourceId: -number }), view = seen && { handle: item, room: "", width: seen[0], height: seen[1], format: seen[2], number, data: samples };
        buffers.set(item, new pictures.Seen(view, unread ? null : height as string | null, !!rgba, unread));
        if (model) {
          const mesh = formed(model);
          buffers.set(mesh, new Undrawn<Columns>(() => {
            pictures.want(mesh);
            throw pictures.card.trouble("late");
          }, 0));
          models.set(mesh, item);
          shown.media.set(number, mesh);
        } else shown.media.set(number, item);
        continue;
      }
      const item = formed(handle);
      buffers.set(item, data === null ? new Undrawn<Columns>(() => lacks("mesh", item), 0) : Object.fromEntries(Object.entries(data as Table<number>).map(([k,v]) => [k,floats(v)])));
      shown.media.set(number, item);
    }
    for (const [id, [inputs, value, all, memory, busy, item, error, waits, summary], numbers, plain] of rows) {
      const revive = (item: unknown): unknown => {
        if (item === "\0?") return undefined;
        if (typeof item === "string") return !item.startsWith("\0") ? item
          : item[1] === "\0" ? item.slice(1) : item[1] === "[" || item[1] === "{" ? joined(item.slice(1))
          : shown.media.get(Number(item.slice(1)));
        if (Array.isArray(item)) return item[0] === "\0+" ? withFields(revive(item[1]) as object, freezeTree(revive(item[2]) as Results)) : lists.mark(item.map(revive));
        return item && typeof item === "object" ? Object.fromEntries(Object.entries(item).map(([k,v]) => [k,revive(v)])) : item;
      };
      const read = plain ? (item: unknown) => item : revive;
      const ports = (group: Results | null) => plain || !group ? group : Object.fromEntries(Object.entries(revive(group) as Results).map(([port, item]) => [port, pictures.comes(item as Picture) ? null : item]));
      const whole = (item: unknown) => {
        let comes = false;
        pictures.find(item, part => { comes ||= pictures.comes(part as Picture); });
        return comes ? null : item;
      };
      const last = (shown.rows.get(id)?.cache ?? {}) as Results, told: Record<string, unknown> = { inputs: ports(inputs), value: ports(value), all: all ? read(all) : undefined, memory: plain ? memory : memory ? Object.fromEntries(Object.entries(read(memory) as Results).map(([name, item]) => [name, item === undefined ? undefined : whole(item)])) : undefined };
      for (const key in told) told[key] = stays(told[key], last[key]);
      shown.rows.set(id, {
        cache: inputs ? freezeTree({ ...told, ...summary, busy, item: item ?? undefined, error, waits }) as unknown as Seen : undefined,
        media: numbers,
      });
    }
    sweepMedia();
  }

  function sweepMedia() {
    const used = shown.rows.held;
    if (shown.media.size > used.size) {
      for (const number of shown.media.keys()) if (!used.has(number)) shown.media.delete(number);
      for (const [key, [numbers]] of shown.lists) if (!numbers.every(number => used.has(number))) shown.lists.delete(key);
    }
  }

  function paintSnapshot({lane: [lane, lanes], tickets, fresh, whole, clock, visible, later, rows, media, motion, windows, held, popup, faces, ahead}: Painting, blocks: readonly Uint8Array<ArrayBuffer>[]) {
    if (fresh) {
      for (const key of ["rows", "media", "lists", "displays", "parts", "counts"] as const) shown[key].clear();
      shown.dropped = [];
    }
    if (rows.length || media.length) receiveRows(rows, media, blocks);
    const moment = (id: string) => clock.groups?.[graph.live.plan.get(id)?.entry.owner ?? ""] ?? clock;
    const steered = ahead && foresee(watch.limit(() => steer(visible[0], ahead, moment(visible[0]))), moment(visible[0]));
    const staged = new Map<unknown, { readonly number: number; readonly used: readonly number[] }>(), painted: (readonly [id: string, face: Shown])[] = [];
    const now = clocks.wall();
    const again: string[] = [];
    let animate = false, transitioning = false, settling = false, waits = false;
    const asks: (readonly [id: string, names: readonly string[]])[] = [], first = lanes * shown.serial + lane, lives = (number?: number) => number !== undefined && (number > first || shown.counts.has(number)), number = (content: unknown, used: readonly number[] = []) => {
      const known = shown.parts.get(content) ?? staged.get(content)?.number;
      if (known !== undefined) return known;
      const own = lanes * ++shown.serial + lane;
      staged.set(content, { number: own, used });
      return own;
    };
    let matching = windows;
    const sameWindows = (before?: Windows) => {
      if (before === matching) return true;
      if (!sameValue(before, windows)) return false;
      matching = before;
      return true;
    };
    each(visible, (id, i) => {
      const pulled = ahead !== undefined || id === held, opened = popup?.node === id ? popup.key : null;
      const { step, cache } = steered ?? { step: graph.live.plan.get(id) ?? fail("display", "unknown node"), cache: shown.rows.get(id)?.cache };
      const old = shown.displays.get(id), asked = faces?.[id];
      if (old && !old.moving && old.step === step && old.cache === cache && old.toolkit === toolkit && sameWindows(old.windows) && old.pulled === pulled && old.opened === opened && sameValue(old.asked, asked) &&
          old.timeout === step.displayTimeout && !(old.until !== undefined && old.until <= now)) {
        if (old.until !== undefined) again.push(id);
        settling ||= old.until !== undefined;
        return;
      }
      const start = probe.on ? probe.now() : 0;
      const frame: Motion = { now, moving: false, still: motion === false, ...old?.step.kind === step.kind && { tracks: old.tracks, views: old.views && [...old.views], lines: old.lines } };
      const lacking = pictures.missing.length;
      pictures.asked.clear();
      unmet.clear();
      if (!old && step.layout?.hands.size) step.layout = undefined;
      const display = describe(step, cache, moment(id), frame, windows, pulled, opened, asked, tickets[i], old?.looks), names = asksOf(cache), unread = !!step.displayTimeout?.tries || names.some(name => !name.endsWith(" pixels"));
      if (names.length) asks.push([id, names]);
      waits ||= unread;
      if (unread || pictures.missing.length > lacking || frame.late && old) {
        again.push(id);
        step.layout = undefined;
        if (probe.on) probe.add("display", id, start);
        return;
      }
      const moving = frame.moving && display.error === undefined;
      if (moving || display.error !== undefined || step.clockTick !== undefined || frame.until !== undefined) again.push(id);
      transitioning ||= moving;
      settling ||= frame.until !== undefined;
      if (step.displayTimeout?.waiting) animate = waits = true;
      const sheet: Sheet = { lives, number, used: [] }, text = editorUi && !whole ? writeDisplay(display, old?.looks, sheet, step.layout) : JSON.stringify(display);
      painted.push([id, {
        step, cache, toolkit, windows, pulled, opened, asked, timeout: step.displayTimeout, text, used: sheet.used, looks: { card: display.card, surface: display.popup?.surface, lines: display.lines },
        tracks: frame.tracks, views: frame.views, lines: frame.lines, until: frame.until,
        moving: moving || display.error !== undefined || step.clockTick !== undefined,
      }]);
      if (probe.on) probe.add("display", id, start);
    });
    const count = (part: number) => {
      const entry = shown.counts.get(part);
      if (entry) entry.count++;
    };
    for (const [content, { number, used }] of staged) {
      shown.parts.set(content, number);
      shown.counts.set(number, { content, used, count: 0 });
      used.forEach(count);
    }
    const changed: string[] = [], replaced: number[] = [], hands: (readonly [string, number, number])[] = [], recovered: string[] = [];
    for (const [id, next] of painted) {
      const old = shown.displays.get(id);
      shown.displays.set(id, next);
      if (old?.timeout && !next.timeout) recovered.push(id);
      if (old?.text === next.text) continue;
      const layout = next.step.layout;
      if (layout?.hands.size) hands.push([id, layout.serial, now]);
      const { used } = next, was = old?.used ?? [];
      used.forEach((number, i) => { if (number !== was[i]) count(number); });
      was.forEach((number, i) => { if (number !== used[i]) replaced.push(number); });
      changed.push(JSON.stringify(id) + ":" + next.text);
    }
    release(replaced);
    const parts: string[] = [], prints: (readonly [number: number, print: number | undefined])[] = [], contents: Uint8Array[] = [];
    for (const [content, { number }] of staged) {
      if (!(content instanceof Print)) parts.push("[" + number + "," + content + "]");
      else {
        prints.push([number, content.number]);
        if (content.number === undefined) contents.push(content.bytes);
      }
    }
    const { dropped } = shown;
    shown.dropped = [];
    const json = '{"again":' + JSON.stringify(again) + ',"hands":' + JSON.stringify(hands) + ',"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":' + JSON.stringify(prints) + ',"dropped":' + JSON.stringify(dropped) + ',"missing":' + JSON.stringify([...new Set(pictures.missing.splice(0))]) + ',"asks":' + JSON.stringify(asks) + ',"waits":' + waits +
      ',"recovered":' + JSON.stringify(recovered) + ',"animate":' + animate + ',"transitioning":' + transitioning + ',"settling":' + settling + ',"awake":' + [...visible, ...later].some(id => graph.live.plan.get(id)?.clockTick !== undefined) + "}";
    return contents.length ? { json, blocks: contents } : json;
  }

  function apart<T>(frame: Motion | undefined, make: () => T) {
    if (!frame) return make();
    const { now, still } = frame, own: Motion = frame.lines = { now, still, moving: false, tracks: frame.lines?.tracks };
    motionFrame = own;
    try { return make(); } finally {
      frame.moving ||= own.moving;
      if (own.until !== undefined) frame.until = Math.min(frame.until ?? Infinity, own.until);
      motionFrame = frame;
    }
  }

  function asksOf(cache: Seen | undefined) {
    const names = new Set(unmet), { asked } = pictures;
    const search = (name: string, part: unknown) => pictures.find(part ?? null, handle => {
      const model = models.get(handle);
      if (model && asked.has(handle)) names.add(name + " columns");
      if (asked.has(handle) || model && asked.has(model)) names.add(name);
      if (asked.get(handle) || model && asked.get(model)) names.add(name + " pixels");
    });
    if (cache && asked.size) for (const [side, ports, every] of sidesOf(cache).slice(0, 2)) {
      for (const key in ports) search(side + key, [ports[key], every?.[key]]);
    }
    if (asked.size) for (const name in cache?.memory) search(HELD + name, [cache.memory[name], cache.all?.memory[name]]);
    return [...names];
  }

  function describe(node: Step | undefined, cache?: Seen, clock = graph.live.state.clock, frame?: Motion, windows?: Windows, pulled = false, opened: string | null = null, asked?: FaceRequest, ticket?: number, before?: Looks): Described {
    const step = node ?? fail("display", "unknown node"), { config, shapes, outputs, bindings } = step;
    if (step.entry.portError !== undefined) return {};
    const display = step.def.display ?? (() => toolkit.standard());
    const busy = cache?.busy ?? works(step, cache);
    const facts: Results & Pick<Seen, "error" | "busy"> & { readonly keys: string[] } = {
      get keys() { return Object.keys(cache?.memory ?? {}).filter(name => name !== ALL); },
      busy, item: cache?.all?.at ?? cache?.item?.[0]?.[0] ?? 0, error: reason(cache?.error ?? faultOf(step.id)), waits: cache?.waits ?? !!cache?.late, diagram: cache?.diagram,
      windows: { monitors: windows?.monitors ?? [], open: windows?.open[step.id] ?? null }, pulled, opened, turns: cache?.item?.map(([, count]) => count),
    };
    const popup: Described["popup"] = opened === null ? undefined : { name: opened };
    const input = (name: string) => cache?.inputs?.[name] ?? null;
    const result = (name: string) => cache?.value?.[name] ?? null;
    const recall = (name: string) => api.atKey(cache?.memory, name);
    const whole = (side: keyof Omit<Everything, "at">, name: string) => cache?.all?.[side][name] ?? (cache?.item ? [] : [side === "inputs" ? input(name) : side === "outputs" ? result(name) : null]);
    const { displayTimeout } = step;
    if (displayTimeout) {
      displayTimeout.cache ??= cache;
      const before = displayTimeout.cache;
      displayTimeout.waiting = displayTimeout.resume || !!displayTimeout.tries || before !== cache &&
        (!sameValue(before?.inputs, cache?.inputs) || !sameValue(before?.all?.inputs, cache?.all?.inputs));
      if (!displayTimeout.waiting || clocks.wall() < displayTimeout.until) {
        step.clockTick = undefined;
        return { popup, error: displayTimeout.error, busy: busy || undefined };
      }
      retry(step, "displayTimeout");
    }
    motionFrame = frame;
    let faults = mediaErrors = step.layout?.mediaErrors ?? new Set<string>();
    let { clockTick } = step;
    let both: (() => readonly [given: Results, held: Results]) | undefined;
    enter(step, undefined, { clock, display: true, cache, all: () => both?.() ?? fail("all", "only the functions of a node can use it") });
    clocks.enter(clock);
    try {
      const last = step.layout;
      const reset = !last || last.moving || !sameValue(last.asked, asked) || (clockTick !== undefined && clockTick !== clock.tick) ||
        Object.entries(last.facts).some(([key, value]) => !sameValue(facts[key], value));
      if (!reset && frame && last.refresh && last.card.face && clockTick === undefined &&
          last.reads.every(([key]) => Number.isFinite(input(key))) && last.results.every(([key]) => Number.isFinite(result(key)))) {
        const changes: { values?: string[] } = { values: [] };
        const face = last.refresh(last.card.face, (key, output) => (output ? result(key) : input(key)) as number, changes);
        const update = changes.values && { base: last.update?.base ?? last.card.face, values: changes.values };
        step.layout = { ...last, card: { root: last.card.root, face }, update, until: frame.until };
      } else if (!step.layout || step.layout.refresh || reset || step.layout.until !== undefined && frame && step.layout.until <= frame.now ||
          step.layout.reads.some(([key, value]) => !sameValue(cache?.inputs?.[key], value)) ||
          step.layout.results.some(([key, value]) => !sameValue(result(key), value)) ||
          step.layout.recalls.some(([key, value]) => !sameValue(recall(key), value)) ||
          step.layout.wholes.some(([side, key, value]) => !sameValue(whole(side, key), value))) {
        const reads = new Map<string, unknown>(), results = new Map<string, unknown>(), recalls = new Map<string, unknown>(), wholes: (readonly [keyof Omit<Everything, "at">, string, unknown])[] = [];
        const met = new Map<unknown, readonly [key: string, output: boolean]>(), noted = <T>(value: T, key: string, output: boolean) => {
          if (value !== null && typeof value === "object") met.set(value, [key, output]);
          return value;
        };
        let controls = true;
        const one = (key: string, control = false) => {
          controls &&= control;
          const value = result(key);
          results.set(key, value);
          return noted(hand(step.outputs[key], value), key, true);
        };
        const everyItem = (side: keyof Omit<Everything, "at">, key: string, only = "") => {
          if (cache?.item && !cache.all?.[side][key]) unmet.add(`${side}.${key} all${only}`);
          const value = whole(side, key);
          wholes.push([side, key, value]);
          return lists.open(value);
        };
        const readInput = (key: string, control = false) => {
          controls &&= control;
          const value = input(key);
          reads.set(key, cache?.inputs?.[key]);
          return noted(hand(step.wants[key], value), key, false);
        };
        clockTick = undefined;
        faults = mediaErrors = new Set();
        let surface: Card | undefined;
        let views = 0;
        const told: Record<string, unknown> = { diagram: cache?.diagram }, was: Looks | undefined = step.layout ?? before;
        const outputNames = Object.keys(outputs);
        const context = Object.freeze({
          config,
          get busy() { return told.busy = facts.busy; },
          get item() { return told.item = facts.item; },
          get error() { return told.error = facts.error; },
          get windows() { return told.windows = facts.windows; },
          keep(view: unknown, fits: (view: unknown) => boolean) {
            told.pulled = pulled;
            const at = views++, old = frame?.views?.[at], kept = pulled && old !== undefined && fits(old) ? old : view;
            if (frame) (frame.views ??= [])[at] = kept;
            return kept;
          },
          open(name: string, build: () => Card) {
            told.opened = opened;
            if (name === opened && cardNow) {
              const { at, count } = cardNow;
              Object.assign(cardNow, { at: name + ":", count: 0 });
              surface = snapshot(build(), "display", false, was?.surface);
              Object.assign(cardNow, { at, count });
            }
            return toolkit.press("open", { name });
          },
        });
        cardError = () => context.busy ? null : context.error as string | null;
        cardWaits = () => (told.waits = facts.waits) ? pictures.card.trouble("late").message : null;
        const { names: bundles } = step.def, grouped = new Set(Object.values(bundles).flat()), inputNames = [...Object.keys(step.settings), ...Object.keys(bundles), ...bindings.map(([name]) => name).filter(name => !grouped.has(name))];
        const taken = (name: string, read: (name: string) => unknown) => Object.hasOwn(step.settings, name) ? config[name] : Object.hasOwn(bundles, name) ? Object.freeze(Object.fromEntries(bundles[name].map(name => [name, read(name)]))) : Object.hasOwn(shapes, name) ? read(name) : undefined;
        const arrived = (name: string) => {
          const value = readInput(name);
          if (!cache?.inputs) return step.fixed[name];
          return cache.inputs[name] === undefined && step.slots[name].free ? undefined : value;
        };
        const held = (name: string) => {
          if (cache?.memory && !Object.hasOwn(cache.memory, name) && !cache.memory[ALL]) unmet.add(HELD + name);
          const value = recall(name);
          recalls.set(name, value);
          return lists.open(value);
        };
        const heldNames = () => {
          if (cache?.memory && !cache.memory[ALL]) unmet.add("memory");
          return told.keys = facts.keys;
        };
        const view = (names: () => readonly string[], read: (name: string) => unknown): Results => new Proxy({}, {
          get: (_, name) => typeof name === "string" ? read(name) : undefined,
          has: (_, name) => typeof name === "string" && names().includes(name),
          ownKeys: () => [...new Set(names())],
          getOwnPropertyDescriptor: (_, name) => typeof name === "string" && names().includes(name) ? { configurable: true, enumerable: true, value: read(name) } : undefined,
        });
        const known = new Set(inputNames), every = () => [...inputNames, ...outputNames, ...heldNames()];
        const last = view(every, name => name === "error" ? context.error : Object.hasOwn(outputs, name) ? one(name) : known.has(name) ? taken(name, arrived) : held(name));
        both = step.spread.length ? () => [
          view(() => inputNames, name => taken(name, name => everyItem("inputs", name))),
          view(() => [...every(), "item"], name => name === "item" ? context.item : Object.hasOwn(outputs, name) ? everyItem("outputs", name) : known.has(name) ? taken(name, name => everyItem("inputs", name)) : everyItem("memory", name)),
        ] : () => [view(() => inputNames, name => taken(name, arrived)), view(() => [...every(), "item"], name => name === "item" ? 0 : last[name])];
        let places = 0;
        const stamp = ticket ?? ++serial, hands = new Map<string, Results>(), wired = (key: string) => step.wired.has(key);
        const stray = (step.entry.interface.stray ?? []).filter(port => !Object.hasOwn(step.groups, port));
        const { unused = [], vacant = [] } = step.entry.interface;
        const covered = unused.filter(key => Object.hasOwn(shapes, key) && !vacant.includes(key) && !stray.includes(key));
        const gone = asked?.gone?.filter(name => !Object.hasOwn(outputs, name)) ?? [];
        cardNow = {
          at: "", count: 0, serial: stamp, hands, wired, guest: asked?.guest, stray: covered.length ? [...stray, ...covered] : stray, gone, refused: refusedBy(step), held: (key: string) => Object.hasOwn(config, key), context, value: (key: string, output: boolean, control?: boolean) => output ? one(key, control) : wired(key) ? readInput(key, control) : config[key] ?? null, kind: (key: string, output: boolean) => saidKind(step, key, output),
          label: (key: string, output: boolean) => (output ? step.entry.interface.labels.outputs?.[key] : step.labels[key]) ?? sentence(key), group: (name: string) => step.groups[name], known: (key: string) => Object.hasOwn(step.slots, key) || Object.hasOwn(step.groups, key),
          inputs: Object.fromEntries(Object.keys(shapes).map(key => [key, step.roles[key] ?? "required"])), vacant, groups: Object.keys(step.groups), outputs: outputNames,
          settings: Object.keys(config).filter(key => !Object.hasOwn(shapes, key)), shown: new Set<string>(), ends: new Map<string, object | null>(), kindOf: (value: unknown) => met.has(value) ? saidKind(step, ...met.get(value)!) : undefined,
          place: () => ({ at: places, room: asked?.places?.[places++] }),
          still(data: Body) {
            const made = snapshot(data, "display", true);
            settled.add(made);
            return made;
          },
        };
        const given = Object.create(null);
        for (const name of known) Object.defineProperty(given, name, { enumerable: true, get: () => taken(name, arrived) });
        const made = toolkit.whole(display.call(step.def.receiver, Object.freeze(given), last)) ?? fail("display", "expected a box");
        const card = snapshot(made, "display", false, was?.card);
        const sets = (): Readonly<Record<Side, Set<string>>> => ({ input: new Set(), output: new Set() }), anchors = sets(), seats = sets();
        const sides: Readonly<Record<Side, object>> = { input: { ...shapes, ...step.groups }, output: outputs };
        function anchor(side: Side, key: string, taken = anchors) {
          if (typeof key !== "string" || !Object.hasOwn(sides[side], key) && !(side === "output" && gone.includes(key))) fail("display", "unknown " + side + " " + key);
          if (taken[side].has(key)) fail("display", "duplicate " + side + " anchor " + key);
          taken[side].add(key);
        }
        function collectAnchor(location: Ends) {
          if (!("input" in location || "output" in location))
            fail("ports", "expected an input or output");
          if ("input" in location) anchor("input", location.input as string);
          if ("output" in location) anchor("output", location.output as string);
          if ("at" in location && !(location.at !== undefined && location.at >= 0 && location.at <= 1))
            fail("ports." + (location.input ?? location.output), "expected a position from 0 to 1");
        }
        const ids = new Set();
        let elements = 0;
        function bind(binding = "") {
          if (!Object.hasOwn(config, binding)) fail("surface", "unknown setting " + binding);
        }
        function accepts(binding: string, type: "string" | "number") {
          const value = config[binding];
          if (value !== null) return type === "number" ? Number.isFinite(value) : typeof value === type;
          const kind = step.slots[binding].kind;
          return (kind.union ?? [kind]).some(part => part.type === type || typeof part.literal === type);
        }
        function collectElement(element: Body, depth = 0, drawn = false) {
          if (depth > 32 || !drawn && ++elements > 4096) fail("surface", "element limit exceeded");
          plain(element, "surface element");
          if (element.id !== undefined) {
            if (typeof element.id !== "string" || !element.id.trim()) fail("surface", "expected an element id");
            if (ids.has(element.id)) fail("surface", "duplicate element id " + element.id);
            ids.add(element.id);
          }
          for (const location of element.anchors ?? []) collectAnchor(location);
          if (element.port) {
            const { name, input } = element.port;
            anchor(input ? "input" : "output", name, seats);
          }
          if (element.press && element.drag) fail("surface", "choose a press or a drag handler");
          if (element.rightPress && element.rightPress.type !== "hand") fail("surface", "expected a right press handler");
          const action = element.press ?? element.drag;
          if (action) {
            const { type = "", binding = "", name = "", data } = action;
            if (type === "action" && name === AGAIN) {
              if (!step.def.background) fail("surface", "only an async execute can run again");
            } else if (type === "action" && built(name)) bind(data?.binding);
            else if (type === "add") {
              if (!Object.hasOwn(step.groups, name)) fail("surface", "expected a group of inputs");
            } else if (type !== "hand" && type !== "open") {
              bind(binding);
              const value = config[binding];
              if (type === "channel" && value !== null && typeof value !== "string") fail("surface", "expected a channel");
              if (["file", "folder", "target", "device", "learn", "window"].includes(type) && !accepts(binding, "string"))
                fail("surface","expected a string setting");
              const drag = type === "slide" || type === "scrub";
              if (drag && !accepts(binding, "number"))
                fail("surface","expected a number setting");
              if (!!element.drag !== drag)
                fail("surface","action does not match gesture");
            }
          }
          if (element.edit) {
            const { binding, action } = element.edit;
            if (element.press || element.drag && (element.drag.type !== "slide" || element.drag.binding !== binding)) fail("surface", "choose a press, a drag or typing");
            if (!action?.startsWith("$gemma.hand ")) bind(binding);
            toolkit.openEdit(element, config, refusedBy(step));
          }
          for (const child of element.children ?? []) collectElement(child, depth + 1, drawn || !!element.canvas);
        }
        if (!card.face || !settled.has(card.root)) collectElement(card.root);
        if (card.face) collectElement(card.face);
        const openEdits = (element: Body) => {
          if (element.edit) toolkit.openEdit(element, config, refusedBy(step));
          element.children?.forEach(openEdits);
        };
        const { wish } = cardNow as { readonly wish?: { readonly port: string; make(): Card } };
        const manyOf = (side: "inputs" | "outputs", key: string) => {
          told.turns = facts.turns;
          if (!cache?.item || side === "inputs" && !step.parts.has(key)) return;
          const { node, port } = step.entry.sources[key] ?? {}, source = side === "inputs" ? graph.live.plan.get(node) : undefined, kind = source && saidKind(source, port, true);
          const count = cache.item.reduce((count, [, own]) => count * own, 1), value = items.isShort(cache.item) ? everyItem(side, key, " of " + step.id) : Array<unknown>(count);
          return { value, kind: kind?.type === "vector" && kind.length === count ? kind : { type: "array", items: saidKind(step, key, side === "outputs") } as Kind };
        };
        const lines = editorUi && (step.doors.length || wish) ? apart(frame, () => step.doors.flatMap((port, i) => {
          const output = port.startsWith(">"), key = output ? port.slice(1) || outputNames[0] : port;
          if (!Object.hasOwn(output ? outputs : shapes, key)) return [];
          const many = () => manyOf(output ? "outputs" : "inputs", key), line = output ? toolkit.showing(key, one(key), many) : toolkit.lineIn(made, key, many);
          if (!line) return [];
          const { plain = false, ...surface } = line, copy = snapshot(surface, "display", false, was?.lines?.[i]?.surface);
          openEdits(copy.root);
          return [{ port: plain ? "=" + key : output ? ">" + key : port, surface: copy }];
        }).concat(wish ? [{ port: wish.port, surface: snapshot(wish.make(), "display", false, was?.lines?.[step.doors.length]?.surface) }] : [])) : undefined;
        if (surface) collectElement(surface.root);
        const limits: Record<string, object> | undefined = asked?.guest ? Object.create(null) : undefined;
        if (limits) for (const key of Object.keys(config)) {
          const slot = step.slots[key];
          if (!slot) continue;
          const kind = slot.kind.optional ?? slot.kind, { min, max, unit, step: increment } = kind.type === "array" && kind.items ? kind.items : kind;
          const color = api.colored(kind);
          const compound = color && outputs[key] && api.colored(outputs[key]);
          const value = compound ? one(key) : undefined;
          const channels = compound ? Object.keys(shapes) : undefined;
          const current = Array.isArray(value) && gap(value, config[key]) < 1e-12 ? config[key] : value;
          limits[key] = { type: kind.type, length: kind.length, optional: !!slot.kind.optional || undefined, min, max, unit, step: increment, color: color || undefined, current, channels, driven: channels?.some(wired) || undefined };
        }
        const refresh = controls && !lines && !hands.size && !surface && !recalls.size && !wholes.length && !frame?.moving
          ? cardNow.refresh : undefined;
        step.layout = { serial: stamp, limits, hands, card, surface, asked, lines, refresh, mediaErrors: faults, facts: told, moving: frame?.moving, until: frame?.until, reads: [...reads], results: [...results], recalls: [...recalls], wholes };
        if (step.past?.displayTimeout) step.past.displayTimeout.over = true;
      } else if (frame) frame.until = step.layout.until;
      const driven: Record<string, unknown> = Object.create(null);
      for (const key of step.fields) {
        if (step.wired.has(key) && Object.hasOwn(config, key)) {
          const current = input(key);
          driven[key] = typeof current === "object" ? null : current;
        }
      }
      const counts = cache?.counts ?? countsOf(step, cache?.inputs, cache?.value);
      if (popup) popup.surface = step.layout.surface;
      const { card, lines } = step.layout;
      const code_error = cache?.error && (cache.place || step.entry.interface.wgsl)
        ? { message: cache.error, place: cache.place } : undefined;
      return { card, popup, lines, driven, code_error, limits: step.layout.limits, counts, item: cache?.item, media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } catch (error) {
      const late = troubleOf(error).passing === "late";
      if (frame) frame.late = late;
      return { popup, item: cache?.item, error: late ? undefined : trace(error),
        media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = cardNow = mediaErrors = cardError = cardWaits = undefined;
      step.clockTick = clocks.leave() ? clock.tick : clockTick;
      leave(null);
    }
  }

  return {
    grabbedStarts, letGo, locate, portCap, installUi, mediaError, nodeError, nodeWaits, previewSnapshot, forgetRows, uiAction, aim, withSettings, offer, paintSnapshot, describe,
  };
};
