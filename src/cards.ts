import { keyboard, plural, shades } from "../libraries/core/internal.ts";
import type { Ends, Kind, Mesh, Picture, Table, Vector2 } from "../libraries/core/index.ts";
import type { Background, Body, Built, Clock, Columns, Config, Def, Draft, Drawn, Entry, Everything, Face, FaceRequest, Fail, Far, Glimpse, Kinds, Line, Media, Memory, Pixels, Plan, Results, Seen, Shared, Show, Sight, Simulation, Source, State, Step, Steps, Strip, Titled, Toolkit, Values, View, Wants, Widget } from "./types.ts";

type Surroundings = Shared & Values & Kinds & Media & Steps & {
  readonly groups: ReturnType<typeof import("./groups.ts").default>; readonly background: Background; readonly Simulation: { tickAt(seconds: number, hz: number): number }; seen(step: Step | undefined, sample: Seen | undefined, wants?: Wants): Seen | undefined;
  tidy(sim: Simulation, state: State): void; faultOf(id: string): string | null | undefined; works(step: Step | undefined, sample: Seen | undefined): boolean;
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
interface Sent extends Pick<Seen, "inputs" | "busy" | "item" | "all"> {
  readonly value: Results | null; readonly memory: Results; readonly wants: number; readonly error: string | null; readonly waits: boolean; readonly media: readonly number[]; readonly looks: readonly Noted[];
}
interface Request { readonly first: number; readonly released: readonly number[]; readonly visible: readonly string[]; readonly now: readonly string[]; readonly inspect?: { readonly from: Source; readonly to: Source; readonly late?: boolean } | null; readonly layout?: boolean; readonly picks: readonly number[]; readonly fresh?: boolean; readonly last: number; readonly whole?: boolean }
interface Hand { readonly begin?: boolean; readonly gesture?: string; readonly x?: number; readonly y?: number; readonly dx?: number; readonly dy?: number; readonly binding?: string; path?: unknown; readonly data?: unknown; readonly rules?: { readonly words?: boolean }; [name: string]: unknown }
interface Grab { readonly id: string; settings: Config; start: Config; readonly from: object; readonly dx: number; readonly dy: number; readonly touched: Set<string>; last?: object }
interface Pulled { readonly id: string; readonly start: Config; readonly clock: Clock; readonly cache?: Seen; readonly sets: Results; readonly from: object; readonly grown: Record<string, string>; readonly base?: number; number?: number }
interface Ahead { readonly begin?: boolean; readonly steps: readonly (readonly [name: null, updates: Config] | readonly [name: string, event: Hand])[] }
interface Windows { readonly monitors: readonly unknown[]; readonly open: Table<unknown> }
interface Painting {
  readonly first: number;
  readonly fresh?: boolean; readonly whole?: boolean; readonly clock: Clock & { readonly groups?: Table<Clock> }; readonly visible: readonly string[]; readonly later: readonly string[]; readonly media: readonly (readonly [number: number, data: Medium, first: number])[];
  readonly rows: readonly (readonly [id: string, row: readonly [inputs: Results | null, value: Results | null, all: unknown, memory: Results | null, busy: boolean, item: Seen["item"] | null, error: string | null, waits: boolean], numbers: readonly number[], plain: boolean])[];
  readonly motion?: boolean; readonly windows?: Windows; readonly held: readonly string[]; readonly popup?: { readonly node: string; readonly key: string } | null; readonly faces?: Table<FaceRequest>; readonly ahead?: Ahead;
}
interface Screen {
  readonly now: number; readonly still: boolean; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: FaceRequest;
}
interface Offered {
  readonly step: Step; readonly sample?: Seen; readonly clock: Clock; readonly memory: Results;
}
interface Motion {
  readonly now: number; readonly still: boolean; moving: boolean; tracks?: unknown; views?: unknown[]; readonly beside?: { faces?: Motion; lines?: Motion }; until?: number; late?: boolean;
}
interface Sheet { readonly pass: number; readonly used: number[]; readonly roots: Body[]; readonly before: readonly Body[]; number(data: unknown, used?: readonly number[]): number }
interface Shown {
  readonly step: Step; readonly cache?: Seen; readonly toolkit: Toolkit; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: FaceRequest; readonly timeout: Step["displayTimeout"]; readonly text: string;
  readonly used: readonly number[]; readonly roots: readonly Body[]; readonly tracks: unknown; readonly views?: readonly unknown[]; readonly beside: Motion["beside"]; readonly until?: number; readonly moving: boolean;
}
interface Ported extends Widget { readonly ends: readonly Ends[]; readonly widget: Widget }
type Slot = { readonly element: Body } | { readonly element?: undefined; readonly list: Widget[]; readonly index: number };
interface Described {
  readonly widgets: readonly Widget[]; readonly popup?: { readonly name: string; surface?: Widget }; readonly error?: string | null; readonly busy?: boolean; readonly item?: Seen["item"]; readonly media_error?: string;
  readonly parts?: readonly Titled[]; readonly faces?: readonly Face[]; readonly lines?: readonly Line[]; readonly driven?: Results; readonly counts?: readonly Table<number>[];
}

export default (api: Surroundings) => {
  "use strict";
  const {
    core: { ui }, toolkit: shippedToolkit, toolkitText, lists, watch, serialize, deserialize, probe, clocks, graph, enter,
    leave, Undrawn, isUnmade, each, retry, buffers, about, formed, withFields, columnsOf, PIECE, written, spelled, spell, posted, unposted, settleAll, settle, trace, troubleOf, tookTooLong,
    reason, mapRecord, named, Print, settled, snapshot, sentence, resolveInputs, tabled, hand, lookWith, pairOf, limited, declared, resolveOutputs, portsOf, localValues, namesOf, buildPlan, within, saidKind,
    pictures, sound, items, tidy, sameValue, bulk, definitions, bundler, faultOf, background, arriving, wireValue, works, seen, excuse, keepLook, mold, models,
  } = api, fail: Fail = api.fail, plain: Values["plain"] = api.plain;
  const { freezeTree } = lists;
  let toolkit: Toolkit & { locate(stack: string): string }, editorUi = false, motionFrame: Motion | undefined, cardNow: { at: string; count: number; readonly [fact: string]: unknown } | undefined, handNow: object | undefined, mediaErrors: Set<string> | undefined, cardError: (() => string | null) | undefined, cardWaits: typeof cardError;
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
    if (!next.ui || !next.gp || typeof next.lower !== "function" || typeof next.compose !== "function")
      fail("ui", "invalid toolkit");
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
  const sent = { rows: new Map<string, Sent>(), flowing: null as readonly string[] | null, serial: 0, numbers: new WeakMap<object, Loan>(), texts: new Map<string, Loan>(), met: new WeakSet() }, BRIEFLY = 1024;

  const { isPicture } = pictures, textured = (told: Medium[0]): told is Drawn => !!told && "texture" in told;
  const inPieces = (item: unknown): boolean => item !== null && typeof item === "object" && (written.has(item) || !((item as readonly unknown[]).length > 1024) &&
    pictures.find(item) >= PIECE && Object.values(item).some(inPieces));

  const UNREAD = "unread", learned = new WeakMap<Def, ReadonlySet<string>>(), nothing: Wants = new Set<string>(), everything: Wants = { has: () => true, size: -1, *[Symbol.iterator]() {} }, HELD = "memory.", ALL = "*";
  function wantsOf(step: Step | undefined, whole: boolean | undefined): Wants {
    const kind = step && definitions.get(step.kind);
    const wants = kind && learned.get(kind) || nothing;
    return whole ? { ...everything, size: -1 - wants.size, has: name => !name.endsWith(" columns") || wants.has(name) } : wants;
  }

  function learn(asked: readonly (readonly [id: string, names: readonly string[]])[]) {
    for (const [id, names] of asked) {
      const kind = definitions.get(graph.live.plan.get(id)?.kind ?? "");
      if (kind) learned.set(kind, new Set([...learned.get(kind) ?? [], ...names]));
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

  const memoryOf = (step: Step, sample: Seen): Results => ({
    ...(step.spread.length ? sample.memory : sample.previous?.state) as Results | null, ...background.job(step.id)?.report ?? (!step.spread.length && sample.report),
    ...sample.curve && (!step.spread.length || sample.curve.picks === items.picks) && { curve: sample.curve },
  });
  const looksOf = (step: Step | undefined, sample: Seen | undefined) => !sample || sample.error && !step?.spread.length ? [] : Object.values(step?.media.looks ?? {});
  const heldNames = (memory: Results, wants: Wants) => wants.has("memory") ? Object.keys(memory) : [...wants].filter(name => name.startsWith(HELD) && !name.includes(" ")).map(name => name.slice(HELD.length));

  function heldBy(step: Step | undefined, sample: Seen | undefined, wants: Wants): Results {
    if (!step || !sample) return nothingHeld;
    const memory = memoryOf(step, sample);
    return Object.fromEntries([...wants.has("memory") ? [[ALL, true] as const] : [], ...heldNames(memory, wants).map(name => [name, typeof memory[name] === "function" ? step.media.looks?.[name]?.made ?? null : memory[name]] as const)]);
  }
  const nothingHeld: Results = Object.freeze({}), sameParts = (a: Results | undefined, b: Results) => !!a && Object.keys(a).length === Object.keys(b).length && Object.keys(b).every(name => a[name] === b[name]);

  const checked = (id: string, key: string, text: unknown) => graph.live.plan.get(id)?.judge(key, text) ?? null;
  const refusedBy = ({ entry }: Step) => entry.interface.refused ?? {};
  const savedValue = (step: Step, key: string) => Object.hasOwn(refusedBy(step), key) ? refusedBy(step)[key].value : step.config[key];
  const complaintOf = (step: Step, sample: Seen | undefined, { list } = pictures.shownIn(step.id)) => sample?.error ?? faultOf(step.id) ??
    (list.some(view => "error" in view && view.error) ? undefined : Object.values(refusedBy(step))[0]?.message) ?? null;

  const SHARE = 1 / 8, PAUSE = 500;

  function lookAt(step: Step, root: Seen, { raw, inputs = {}, value, item = [] }: Seen, memory: Results, name: string, { wait, count }: { readonly wait?: boolean; readonly count: number }) {
    const { id, settings, runner, spread, media: { looks } } = step, old = looks?.[name], basis = [settings, inputs, value, memory], moment = api.groups.clock(step.entry.owner);
    if (old && !old.late && sameValue(old.basis, basis) && (old.moment === undefined || old.moment === moment.tick)) return;
    const rest = old && !wait ? old.fault && old.late ? PAUSE : old.cost * (sameValue(old.basis[0], settings) ? count / SHARE : 1) : 0;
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
  function wantedIn(id: string, wants: Wants, sample: Seen, facts: unknown, room: Vector2) {
    const wanted: (readonly [path: string, handle: Picture, room: Vector2, local: boolean])[] = [], rooms = new Map<Picture, Vector2>(), sides = sidesOf(sample);
    const add = (path: string, room: Vector2, local = false) => {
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
      pictures.find(ports[port], add(side + port + " ", room));
    for (const [side, , every] of sides) for (const port in every) if (wants.has(side + port))
      pictures.find(every[port], add("all " + side + port + " ", pictures.roomFor(every[port].length, room)));
    let count = 0;
    pictures.find(facts, handle => { if (isPicture(handle) || models.has(handle)) count++; });
    pictures.find(facts, add("facts ", pictures.roomFor(count, room), true));
    return wanted;
  }

  function follow(id: string, whole: boolean | undefined, room: Vector2) {
    const { samples, previews = samples, observed = previews } = graph.live.state, step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, observed.get(id), wants);
    if (sample) pictures.follow(id, wantedIn(id, wants, sample, Object.values(heldBy(step, sample, wants)), room), !!whole, room, () => follow(id, false, room));
  }

  function drawPictures(visible: readonly string[], picks: readonly number[], whole: boolean | undefined, rooms: Table<Vector2> | null, asked: Parameters<typeof learn>[0]) {
    learn(asked);
    const { samples, previews = samples, observed = previews } = graph.live.state;
    items.pick(picks);
    pictures.sweep();
    const count = Math.max(1, visible.filter(id => graph.live.plan.get(id)?.media.looks).length);
    each(visible, id => {
      const step = graph.live.plan.get(id), wants = wantsOf(step, whole), root = observed.get(id), sample = seen(step, root, wants), old = sent.rows.get(id);
      if (!step || !sample) return;
      const known = old?.wants === wants.size ? old : null, held = memoryOf(step, sample), { looks = {} } = step.media;
      for (const name in looks) if (typeof held[name] !== "function") delete looks[name];
      if (root && (!sample.error || step.spread.length)) for (const name of heldNames(held, wants)) if (typeof held[name] === "function") lookAt(step, root, sample, held, name, { wait: whole, count });
      const memory = heldBy(step, sample, wants), room = rooms ? rooms[id] ?? pictures.TINY : pictures.ROOM;
      if (known && pictures.fits(id, room) && !pictures.late(id) && known.inputs === sample.inputs && known.value === sample.value && sameParts(known.memory, memory)) return;
      follow(id, whole, room);
      for (const [side, ports, before] of [["inputs.", sample.inputs, known?.inputs], ["outputs.", sample.value, known?.value]] as const)
        for (const port in ports) if (ports[port] !== before?.[port] && wants.has(side + port)) pictures.find(ports[port], mold);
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
  function previewSnapshot({visible, now, inspect, layout, picks, fresh, last, whole, first, released}: Request) {
    for (const key of released) offered.delete(key);
    latest = first + now.length - 1;
    items.pick(picks);
    if (fresh) {
      sent.rows.clear();
      sent.flowing = null;
    }
    sent.serial = Math.max(sent.serial, last);
    const { state } = graph.live, samples = state.observed ?? state.previews ?? state.samples;
    const errors: Record<string, string> = Object.create(null), flowing: string[] = [];
    if (!layout) {
      const near = new Set(visible);
      for (const step of graph.live.demand(inspect ? [...visible, inspect.from.node] : visible)) {
        const { id } = step, sample = samples.get(id), value = sample?.value;
        const error = near.has(id) ? complaintOf(step, sample) : sample?.error ?? faultOf(id);
        if (error) errors[id] = error;
        for (const port in value) if (value[port] !== null) flowing.push(id, port);
      }
      for (const id of near) for (const { by, error } of pictures.shownIn(id).blames)
        if (by && error && (!near.has(by) || !pictures.shownIn(by).list.some(view => "error" in view && view.error))) errors[by] ??= error;
    }
    const { flowing: prior } = sent, steady = layout || prior?.length === flowing.length && flowing.every((name, i) => name === prior[i]);
    const held = new Set<number>();
    for (const { media } of sent.rows.values()) for (const number of media) held.add(number);
    for (const [text, { number }] of sent.texts) if (!held.has(number)) sent.texts.delete(text);
    const next = new Map<string, Sent & { readonly plain: boolean; readonly text: string }>(), media = new Map<number, Lent>();
    const lend = (part: unknown, uses: Set<number>, describe: (parts: Set<number>) => Lent) => {
      const known = (typeof part === "string" ? sent.texts : sent.numbers) as Map<unknown, Loan>;
      let entry = known.get(part);
      if (!entry || !held.has(entry.number) && !media.has(entry.number)) {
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
    let late = false, ports = new Set<unknown>();
    let ticket = first;
    for (const id of now) {
      const old = sent.rows.get(id), step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, samples.get(id), wants);
      const inputs = sample?.inputs, value = sample?.value ?? null;
      const { item, all, busy = works(step, sample) } = sample ?? {};
      const views = pictures.shownIn(id), memory = heldBy(step, sample, wants), looks = looksOf(step, sample);
      if (step) offered.set(ticket, { step, sample, clock: api.groups.clock(step.entry.owner), memory: sample ? { ...memoryOf(step, sample), ...memory } : memory });
      ticket++;
      const error = step ? complaintOf(step, sample, views) ?? looks.find(({ fault }) => fault)?.fault ?? views.fault ?? null : null, waits = !!(sample?.late || looks.some(({ waits }) => waits));
      late ||= views.late || looks.some(({ late }) => late) || busy && !step?.def.background;
      if (old && old.looks.length === views.list.length && old.looks.every((view, i) => view === views.list[i]) &&
          old.wants === wants.size && old.busy === busy &&
          sameParts(old.memory, memory) && old.error === error && old.waits === waits && sameValue(old.item, item) && sameValue(old.inputs, inputs) &&
          sameValue(old.value, value) && sameValue(old.all, all)) {
        Object.assign(old, { inputs, value, all });
        continue;
      }
      const numbers = new Set<number>(), groups: readonly unknown[] = [inputs ?? null, value, all?.inputs, all?.outputs, all?.memory], parts: readonly unknown[] = [inputs ?? null, value, all, memory], told = Object.values(memory);
      ports = new Set(groups.flatMap(group => Object.values(group ?? {})));
      const plain = !told.includes(undefined) && told.every(pictures.isLight) && ports.values().every(pictures.isLight);
      const lent = (part: unknown, ...how: Lent) => lend(part, numbers, () => how);
      let read = false, pixels = false, columns = false;
      const named = new WeakSet<object>();
      const text = JSON.stringify(parts, plain ? undefined : function (this: unknown, key: string, item: unknown) {
        if (this === inputs || this === value || this === all?.inputs || this === all?.outputs) {
          const name = (this === inputs || this === all?.inputs ? "inputs." : "outputs.") + key;
          [read, pixels, columns] = [wants.has(name), wants.has(name + " pixels"), wants.has(name + " columns")];
        } else if (this === memory || this === all?.memory) {
          [read, pixels, columns] = [true, wants.has(HELD + key + " pixels"), wants.has(HELD + key + " columns")];
          if (item === undefined) return "\0?";
        }
        const pair = named.has(this as object);
        if (pair && key === "0") return "\0+";
        if (typeof item === "string" && item.startsWith("\0")) return "\0" + item;
        if (sound.isSound(item)) return "\0!" + JSON.stringify(item);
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
      }).slice(0, -1) + "," + JSON.stringify([busy, item, error, waits]).slice(1);
      next.set(id, { inputs, value, memory, wants: wants.size, busy, item, all, error, waits, plain, text, media: [...numbers], looks: views.list });
    }
    const blocks: ArrayBufferView[] = [], counts: (readonly [count: number, view: boolean])[] = [];
    const contents: (readonly [number: number, data: Medium])[] = [], owed = new Set<number>();
    each([...media], ([number, [item, read, words, pixels]]) => {
      const first = blocks.length;
      const data = mediaData(a => blocks.push(a) - 1 - first, item, read, words), picture = textured(data[0]);
      if (!picture && data[3]) owed.add(number);
      counts.push([blocks.length - first, picture && !pixels]);
      contents.push([number, data]);
    });
    const json = '{"rows":[' + Array.from(next, ([id, row]) =>
      "[" + JSON.stringify(id) + "," + row.text + "," + JSON.stringify(row.media) + "," + row.plain + "]").join() + "]," +
      JSON.stringify({
        media: contents, blocks: counts,
        clock: { ...state.clock, groups: api.groups.moments() }, errors,
        sample: inspect ? carried(inspect, samples) : undefined,
        flowing: steady ? undefined : flowing, late: late || owed.size > 0,
      }).slice(1);
    for (const [id, { plain, text, ...row }] of next) {
      if (row.media.some(number => owed.has(number))) sent.rows.delete(id);
      else sent.rows.set(id, row);
    }
    if (!steady) sent.flowing = flowing;
    return blocks.length ? { json, blocks } : json;
  }

  const unmet = new Set<string>(), shown = {
    rows: new Map<string, { readonly cache?: Seen; readonly media: readonly number[] }>(), media: new Map<number, unknown>(), lists: new Map<string, readonly [numbers: readonly number[], list: unknown]>(), displays: new Map<string, Shown>(),
    parts: new Map<unknown, number>(), counts: new Map<number, { readonly content: unknown; readonly used: readonly number[]; count: number }>(), dropped: [] as number[], serial: 0, pass: 0,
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

  function forgetRows(next: Plan) {
    const { plan } = graph.live, stays = (id: string) => next.has(id) && next.get(id)?.kind === plan.get(id)?.kind;
    for (const { rows } of [sent, shown]) for (const id of rows.keys()) if (!stays(id)) rows.delete(id);
    for (const id of pictures.rows.keys()) if (!stays(id)) pictures.leave(id);
    for (const id of pressed.keys()) if (!stays(id)) pressed.delete(id);
    for (const [id, { used }] of shown.displays) {
      if (stays(id)) continue;
      shown.displays.delete(id);
      release(used);
    }
  }

  function alike(a: unknown, b: unknown): boolean {
    if (a === b) return true;
    if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
    for (const key in a) if (!alike((a as Results)[key], (b as Results)[key])) return false;
    for (const key in b) if (!(key in a)) return false;
    return true;
  }

  const sharedRoots = new WeakMap<Body, { readonly copy: Body; readonly number: number; readonly pass: number }>(), LOOKS = ["style", "hover", "active", "armed", "shut", "image"];
  function shareRoot(root: Body, sheet: Sheet) {
    const was = sheet.before[sheet.roots.push(root) - 1];
    let known = sharedRoots.get(root);
    if (!known || root !== was && known.pass !== sheet.pass && !shown.counts.has(known.number)) {
      const used: number[] = [], part = (now: unknown, before?: unknown, number?: unknown) => {
        const found = before != null && alike(now, before) ? number as number : sheet.number(now);
        used.push(found);
        return found;
      };
      const element = (item: Body, was?: Body, told?: Body): Body => {
        const copy: Record<string, unknown> = { ...item }, { image, canvas, children } = item;
        if (image?.pixels instanceof Print) copy.image = { ...image, pixels: part(image.pixels) };
        for (const key of LOOKS) if (copy[key] != null) copy[key] = part(copy[key], was?.[key], told?.[key]);
        if (canvas) copy.canvas = { ...canvas, commands: canvas.commands.map((command, i) => part(command, was?.canvas?.commands[i], told?.canvas?.commands[i])) };
        if (children) copy.children = children.map((child, i) => element(child, was?.children?.[i], told?.children?.[i]));
        return copy;
      };
      const copy = element(root, was, was && sharedRoots.get(was)?.copy);
      sharedRoots.set(root, known = { copy, number: sheet.number(copy, used), pass: sheet.pass });
    }
    sheet.used.push(known.number);
    return known.number;
  }

  function shareParts(widget: Widget, sheet: Sheet): object {
    const copy: Record<string, unknown> = { ...widget };
    if (widget.widget) copy.widget = shareParts(widget.widget, sheet);
    if (widget.children) copy.children = widget.children.map(child => shareParts(child, sheet));
    if (widget.root) copy.root = shareRoot(widget.root, sheet);
    if (widget.face) copy.face = shareRoot(widget.face, sheet);
    return copy;
  }

  const mapped = (values: Results, change: (value: unknown, key: string) => unknown) => Object.fromEntries(Object.entries(values).map(([key, value]) => [key, change(value, key)]));
  const record = (value: unknown): value is Results => value !== null && typeof value === "object" && Object.getPrototypeOf(value) === Object.prototype;
  function meet(own: Grab, settings: Config, updates: Config) {
    let lost = false;
    const carried = (old: unknown, was: unknown, now: unknown): unknown => {
      if (sameValue(was, now)) return old;
      if (sameValue(old, was)) return now;
      const all = [old, was, now];
      if (all.every(Number.isFinite)) return Number(old) + Number(now) - Number(was);
      if (Array.isArray(old) && Array.isArray(was) && Array.isArray(now) && old.length === now.length && was.length === now.length) return now.map((value, i) => carried(old[i], was[i], value));
      if (record(old) && record(was) && record(now) && Object.keys(now).every(key => key in old && key in was)) return { ...old, ...mapped(now, (value, key) => carried(old[key], was[key], value)) };
      lost ||= typeof now === "object";
      return now;
    };
    for (const side of ["settings", "start"] as const) own[side] = Object.freeze({ ...own[side], ...mapped(updates, (value, key) => carried(own[side][key], settings[key], value)) });
    if (lost) Object.assign(own, { ...own.last, start: Object.freeze({ ...own.start, ...settings, ...updates }) });
  }

  let serial = 0;
  function offeredHand(step: Step, name: string, screen: Screen | null) {
    const key = Number(name.slice(name.lastIndexOf(" ") + 1)), face = offered.get(key);
    if (!screen || !face || face.step.id !== step.id) return;
    const { clock, sample } = face, again = key <= (pressed.get(step.id) ?? 0);
    const basis: Step = { ...(again ? step : face.step), layout: undefined, clockTick: undefined };
    const { state } = graph.live, current = again && api.groups.clock(step.entry.owner).tick === clock.tick ? seen(step, (state.observed ?? state.samples).get(step.id), everything) : undefined;
    const cache = sample && {
      ...sample, memory: current ? memoryOf(step, current) : face.memory,
      inputs: again ? localValues(sample.inputs ?? {}, step.locals, step.wired) : sample.inputs,
      value: current?.value ?? sample.value,
    };
    const { now, still, windows, pulled, opened, asked } = screen;
    describe(basis, cache, clock, { now, still, moving: false }, windows ?? undefined, pulled, opened, asked ?? undefined, key);
    const sets = basis.layout?.hands.get(name);
    return sets && { clock, cache, sets };
  }
  const pathOf = (path: string) => toolkit.readPath(path).map(part => /^(0|[1-9]\d*)$/.test(part) ? Number(part) : part);
  function handed(step: Step, name: string, values: Hand, screen: Screen | null) {
    const { id, groups, wired } = step, { begin, gesture, x, y, dx, dy, fine, zoom, shift = false, held = true, text, pixels, rules } = values, pulling = gesture === "drag", grip = id + " " + name;
    let own = pulls.get(grip);
    if (begin || !pulling || !own) {
      const face = offeredHand(step, name, screen);
      if (!face) return {};
      own = { id, ...face, start: step.config, from: { x, y }, grown: {}, base: own?.number };
      if (pulling) pulls.set(grip, own);
    }
    if (!pulling || !held) pulls.delete(grip);
    const value = rules?.words ? toolkit.editedWords({ ...values, start: own.start, config: own.start })
      : rules ? own.number = toolkit.editedNumber({ ...values, config: {}, start: {}, path: "", rules: { from: own.base, ...rules } }) : text;
    const cell = typeof values.path === "string" && values.path && { [Symbol.for("gemma.cell")]: freezeTree({ path: pathOf(values.path), gesture, text: value ?? "" }) };
    const event = freezeTree({ x, y, dx, dy, from: own.from, held, shift, ...(value !== undefined || pixels !== undefined) && { value }, ...cell }), sets = Object.entries(own.sets), updates: Record<string, unknown> = {};
    if (!sets.length && step.def.background) background.again(step.id);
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

  function partly(step: Step, key = ""): Config {
    const first = step.config[key], held = savedValue(step, key);
    if (held === first || !Array.isArray(first) || !Array.isArray(held)) return step.config;
    return { ...step.config, [key]: first.map((part, i) => typeof held[i] === typeof part ? held[i] : part) };
  }

  const AGAIN = "$gemma.again", EDIT = "$gemma.edit", built = (name: string) => Object.hasOwn(toolkit.settingActions, name) && toolkit.settingActions[name];

  function uiAction(step: Step, name: string, values: Hand | null, screen: Screen | null) {
    const { samples, observed = samples } = graph.live.state;
    const updates = name.startsWith("$gemma.hand ") ? handed(step, name, values ?? {}, screen)
      : act(step, name, values, api.groups.clock(step.entry.owner), () => seen(step, observed.get(step.id) ?? graph.live.glance(step.id)));
    if (Object.keys(updates).length) pressed.set(step.id, latest);
    return updates;
  }

  function act(step: Step, name: string, values: Hand | null | undefined, clock: Clock, seen: () => Seen | undefined): Config {
    const { id } = step, inputs = () => seen()?.inputs ?? {};
    if (name === AGAIN && step.def.background) {
      background.again(id);
      return {};
    }
    const edit = name === EDIT, handler: false | ((event: object) => unknown) = edit ? toolkit.editSetting : built(name) || Object.hasOwn(step.def.actions, name) && step.def.actions[name];
    if (!handler) fail("action", "unknown action " + name);
    clocks.enter(clock);
    const { begin, gesture, x, y, dx = 0, dy = 0 } = values ?? {}, config = edit ? partly(step, values?.binding) : step.config;
    const came = () => bundler(namesOf(step.groups))(lists.view(localValues(portsOf(step, inputs()), step.locals, step.wired), (value, key) => tabled(step.wants[key]) ? hand(step.wants[key], value) : lists.open(value)));
    const grip = JSON.stringify([id, name, values?.binding, values?.path, values?.data]);
    let own = grabbed.get(grip);
    if (begin || gesture !== "drag" || !own) {
      const start: Record<string, unknown> = { ...config };
      if (!edit) for (const [key, value] of Object.entries(came())) if (step.wired.has(key) || !Object.hasOwn(start, key)) start[key] = value;
      own = { id, settings: step.config, start: Object.freeze(start), from: { x, y }, dx, dy, touched: new Set() };
      if (gesture === "drag") grabbed.set(grip, own);
      else grabbed.delete(grip);
    }
    const { start, touched } = own;
    own.last = { dx, dy };
    const slot = edit && step.slots[values?.binding ?? ""];
    const event: Hand = { ...values, config, start, ...slot && { first: slot.value, kind: slot.kind } };
    if (!edit) {
      if (event.rules?.words) event.text = toolkit.editedWords(event);
      else if (event.rules && ["type", "drag"].includes(event.gesture ?? "")) event.value = toolkit.editedNumber(event);
      if (event.path !== undefined) event.path = pathOf(event.path as string);
      Object.assign(event, { from: own.from, dx: dx - own.dx, dy: dy - own.dy });
      Object.assign(event, toolkit.hand(event));
      Object.assign(event, { connected: step.def.connected, names: namesOf(step.groups) });
    }
    Object.values(event).forEach(freezeTree);
    let present: Results | undefined;
    if (!edit) Object.defineProperty(event, "inputs", { get: () => present ??= came(), enumerable: true });
    const updates = mapRecord(within(step, () => handler(Object.freeze(event))) as Config, "action", snapshot);
    if (!edit && (Object.keys(updates).length || !event.dx && !event.dy)) for (const key of touched) if (!Object.hasOwn(updates, key)) updates[key] = own.settings[key];
    for (const key of Object.keys(updates)) {
      if (!Object.hasOwn(step.config, key)) fail("action", "unknown setting " + key);
      const value = updates[key] = limited(step.slots[key].kind, updates[key]);
      if (step.wired.has(key) && step.fields.has(key) || sameValue(value, savedValue(step, key))) delete updates[key];
      else touched.add(key);
    }
    for (const other of grabbed.values()) if (other !== own && other.id === id) meet(other, step.config, updates);
    return updates;
  }

  const BRIEF = 50;
  let held: Step | undefined, foresees = false;
  function steer(id: string, { begin, steps }: Ahead, clock: Clock) {
    const { cache } = shown.rows.get(id) ?? {};
    if (begin) {
      letGo();
      [held, foresees] = [graph.live.plan.get(id), true];
    }
    if (held?.id !== id || !cache) fail(id, "no sample to draw the control from");
    const { inputs = {} } = cache;
    let step = held;
    for (const [name, event] of steps) held = step = withSettings(step, name === null ? event : act(step, name, event, clock, () => cache)) ?? fail(id, "the setting changes its ports");
    return { step, cache: Object.freeze({ ...cache, inputs: { ...step.settings, ...localValues(inputs, step.locals, step.wired) } }) };
  }

  function foresee({ step, cache }: ReturnType<typeof steer>, clock: Clock): ReturnType<typeof steer> {
    const { alone } = step;
    if (!foresees || !alone || step.run === graph.live.plan.get(step.id)?.run || cache.all || cache.error || JSON.stringify(step.outputs).includes('"sound"') ||
        pictures.isCarrier(step)) return { step, cache };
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
    if (kind !== Object.getPrototypeOf(was) || kind !== Object.prototype && kind !== Array.prototype) return now;
    let same = true, count = 0;
    for (const key of Object.keys(next)) {
      const item = next[key] = stays(next[key], last[key]);
      if (key !== before[count++] || item !== last[key]) same = false;
    }
    return same && count === before.length ? was : now;
  }

  const lentPart = (number: unknown) => shown.media.get(Number(number));

  function paintSnapshot({first, fresh, whole, clock, visible, later, rows, media, motion, windows, held, popup, faces, ahead}: Painting, blocks: readonly Uint8Array<ArrayBuffer>[]) {
    const tickets = new Map(visible.map((id, i) => [id, first + i]));
    if (fresh) {
      for (const key of ["rows", "media", "lists", "displays", "parts", "counts"] as const) shown[key].clear();
      shown.dropped = [];
    }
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
    for (const [id, [inputs, value, all, memory, busy, item, error, waits], numbers, plain] of rows) {
      const revive = (item: unknown): unknown => {
        if (item === "\0?") return undefined;
        if (typeof item === "string") return !item.startsWith("\0") ? item
          : item[1] === "!" ? sound.fromCard(JSON.parse(item.slice(2)))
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
      const last = (shown.rows.get(id)?.cache ?? {}) as Results, told: Record<string, unknown> = { inputs: ports(inputs), value: ports(value), all: all ? read(all) : undefined, memory: memory ? Object.fromEntries(Object.entries(read(memory) as Results).map(([name, item]) => [name, item === undefined ? undefined : whole(item)])) : undefined };
      for (const key in told) told[key] = stays(told[key], last[key]);
      shown.rows.set(id, {
        cache: inputs ? freezeTree({ ...told, busy, item: item ?? undefined, error, waits }) as unknown as Seen : undefined,
        media: numbers,
      });
    }
    if (rows.length && shown.media.size) {
      const used = new Set<number>();
      for (const row of shown.rows.values()) for (const number of row.media) used.add(number);
      for (const number of shown.media.keys()) if (!used.has(number)) shown.media.delete(number);
      for (const [key, [numbers]] of shown.lists) if (!numbers.every(number => used.has(number))) shown.lists.delete(key);
    }
    const moment = (id: string) => clock.groups?.[graph.live.plan.get(id)?.entry.owner ?? ""] ?? clock;
    const steered = ahead && foresee(watch.limit(() => steer(visible[0], ahead, moment(visible[0]))), moment(visible[0]));
    const staged = new Map<unknown, { readonly number: number; readonly used: readonly number[] }>(), painted: (readonly [id: string, face: Shown])[] = [];
    const now = clocks.wall();
    let animate = false, transitioning = false, settling = false, waits = false;
    const asks: (readonly [id: string, names: readonly string[]])[] = [], pass = ++shown.pass, number = (data: unknown, used: readonly number[] = []) => {
      const content = data instanceof Print ? data : JSON.stringify(data), known = shown.parts.get(content) ?? staged.get(content)?.number;
      if (known !== undefined) return known;
      staged.set(content, { number: ++shown.serial, used });
      return shown.serial;
    };
    each(visible, id => {
      const pulled = ahead !== undefined || held.includes(id), opened = popup?.node === id ? popup.key : null;
      const { step, cache } = steered ?? { step: graph.live.plan.get(id) ?? fail("display", "unknown node"), cache: shown.rows.get(id)?.cache };
      const old = shown.displays.get(id), asked = faces?.[id];
      if (old && !old.moving && old.step === step && old.cache === cache && old.toolkit === toolkit && sameValue(old.windows, windows) && old.pulled === pulled && old.opened === opened && sameValue(old.asked, asked) &&
          old.timeout === step.displayTimeout && !(old.until !== undefined && old.until <= now)) {
        settling ||= old.until !== undefined;
        return;
      }
      const start = probe.on ? probe.now() : 0;
      const frame: Motion = { now, moving: false, still: motion === false, beside: {}, ...old?.step.kind === step.kind && { tracks: old.tracks, views: old.views && [...old.views], beside: { faces: asked?.parts && old.beside?.faces, lines: step.doors.length ? old.beside?.lines : undefined } } };
      const lacking = pictures.missing.length;
      pictures.asked.clear();
      unmet.clear();
      if (!old && step.layout?.hands.size) step.layout = undefined;
      const display = describe(step, cache, moment(id), frame, windows, pulled, opened, asked, tickets.get(id)), names = asksOf(cache), unread = names.some(name => !name.endsWith(" pixels"));
      if (names.length) asks.push([id, names]);
      waits ||= unread;
      if (unread || pictures.missing.length > lacking || frame.late && old) {
        step.layout = undefined;
        return;
      }
      const moving = frame.moving && display.error === undefined;
      transitioning ||= moving;
      settling ||= frame.until !== undefined;
      if (step.displayTimeout?.waiting) animate = true;
      const sheet: Sheet = { pass, number, used: [], roots: [], before: old?.roots ?? [] };
      const text = JSON.stringify(editorUi && !whole
        ? {
          ...display, widgets: display.widgets.map(widget => shareParts(widget, sheet)),
          popup: display.popup?.surface ? { ...display.popup, surface: shareParts(display.popup.surface, sheet) } : display.popup,
          faces: display.faces?.map(face => ({ ...face, widget: shareParts(face.widget, sheet) })),
          lines: display.lines?.map(line => ({ ...line, widget: shareParts(line.widget, sheet) })),
        } : display);
      painted.push([id, {
        step, cache, toolkit, windows, pulled, opened, asked, timeout: step.displayTimeout, text, used: sheet.used, roots: sheet.roots,
        tracks: frame.tracks, views: frame.views, beside: frame.beside, until: frame.until,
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
    const changed: string[] = [], replaced: number[] = [], hands: (readonly [string, number, number])[] = [];
    for (const [id, next] of painted) {
      const old = shown.displays.get(id);
      shown.displays.set(id, next);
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
    const json = '{"hands":' + JSON.stringify(hands) + ',"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":' + JSON.stringify(prints) + ',"dropped":' + JSON.stringify(dropped) + ',"missing":' + JSON.stringify([...new Set(pictures.missing.splice(0))]) + ',"asks":' + JSON.stringify(asks) + ',"waits":' + waits +
      ',"animate":' + animate + ',"transitioning":' + transitioning + ',"settling":' + settling + ',"awake":' + [...visible, ...later].some(id => graph.live.plan.get(id)?.clockTick !== undefined) + "}";
    return contents.length ? { json, blocks: contents } : json;
  }

  function apart<T>(frame: Motion | undefined, side: "faces" | "lines", make: () => T) {
    if (!frame) return make();
    const { now, still, beside = {} } = frame, own: Motion = beside[side] = { now, still, moving: false, tracks: beside[side]?.tracks };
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

  const unknown = new Proxy({}, { get(_, key) { if (typeof key === "string") fail("display", "unknown output " + key); } });
  function given(names: Iterable<string>, read: (key: string) => unknown, base: object = unknown) {
    const all = Object.create(base);
    for (const key of names) Object.defineProperty(all, key, { enumerable: true, get: () => read(key) });
    return Object.freeze(all);
  }

  function describe(node: Step | undefined, cache?: Seen, clock = graph.live.state.clock, frame?: Motion, windows?: Windows, pulled = false, opened: string | null = null, asked?: FaceRequest, ticket?: number): Described {
    const step = node ?? fail("display", "unknown node"), { config, shapes, outputs, bindings } = step;
    const display = step.def.display ?? (() => toolkit.standard());
    const busy = cache?.busy ?? works(step, cache);
    const facts: Results & Pick<Seen, "error" | "busy"> = {
      busy, item: cache?.all?.at ?? cache?.item?.[0]?.[0] ?? 0, error: reason(cache?.error ?? faultOf(step.id)), waits: cache?.waits ?? !!cache?.late,
      windows: { monitors: windows?.monitors ?? [], open: windows?.open[step.id] ?? null }, pulled, opened,
    };
    const popup: Described["popup"] = opened === null ? undefined : { name: opened };
    const input = (name: string) => cache?.inputs?.[name] ?? null;
    const result = (name: string) => cache?.value?.[name] ?? null;
    const recall = (name: string) => cache?.memory?.[name];
    const whole = (side: keyof Omit<Everything, "at">, name: string) => cache?.all?.[side][name] ?? (cache?.item ? [] : [side === "inputs" ? input(name) : side === "outputs" ? result(name) : null]);
    const { displayTimeout } = step;
    if (displayTimeout) {
      displayTimeout.cache ??= cache;
      displayTimeout.waiting = displayTimeout.cache !== cache && displayTimeout.wait < Infinity;
      if (!displayTimeout.waiting || clocks.wall() < displayTimeout.until) {
        step.clockTick = undefined;
        return { widgets: [], popup, error: displayTimeout.error, busy: busy || undefined };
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
      if (!step.layout || step.layout.moving || !sameValue(step.layout.asked, asked) || step.layout.until !== undefined && frame && step.layout.until <= frame.now ||
          (clockTick !== undefined && clockTick !== clock.tick) ||
          Object.entries(step.layout.facts).some(([key, value]) => !sameValue(facts[key], value)) ||
          step.layout.reads.some(([key, value]) => !sameValue(input(key), value)) ||
          step.layout.results.some(([key, value]) => !sameValue(result(key), value)) ||
          step.layout.recalls.some(([key, value]) => !sameValue(recall(key), value)) ||
          step.layout.wholes.some(([side, key, value]) => !sameValue(whole(side, key), value))) {
        const reads = new Map<string, unknown>(), results = new Map<string, unknown>(), recalls = new Map<string, unknown>(), wholes: (readonly [keyof Omit<Everything, "at">, string, unknown])[] = [];
        const met = new Map<unknown, readonly [key: string, output: boolean]>(), noted = <T>(value: T, key: string, output: boolean) => {
          if (value !== null && typeof value === "object") met.set(value, [key, output]);
          return value;
        };
        const one = (key: string) => {
          const value = result(key);
          results.set(key, value);
          return noted(hand(step.outputs[key], value), key, true);
        };
        const everyItem = (side: keyof Omit<Everything, "at">, key: string) => {
          if (cache?.item && !cache.all?.[side][key]) unmet.add(`${side}.${key} all`);
          const value = whole(side, key);
          wholes.push([side, key, value]);
          return lists.open(value);
        };
        const ports = Object.fromEntries(
          bindings.map(([key, source]) => [
            key,
            Object.freeze({
              name: key,
              connected: !!source,
              label: step.labels[key],
              shape: named(shapes[key]),
              get value() {
                const value = input(key);
                reads.set(key, value);
                return noted(hand(step.wants[key], value), key, false);
              },
              get all() { return everyItem("inputs", key); },
            }),
          ]),
        );
        clockTick = undefined;
        faults = mediaErrors = new Set();
        let surface: Widget | undefined;
        let views = 0;
        const told: Record<string, unknown> = {};
        const outputNames = Object.keys(outputs);
        const context = Object.freeze({
          config, ports: Object.freeze({ ...ports, ...mapRecord(namesOf(step.groups), "ports", names => Object.freeze(names.map(name => ports[name]))) }), outputs: given(outputNames, one), allOutputs: given(outputNames, key => everyItem("outputs", key)),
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
          open(name: string, build: () => Widget) {
            told.opened = opened;
            if (name === opened && cardNow) {
              const { at, count } = cardNow;
              Object.assign(cardNow, { at: name + ":", count: 0 });
              surface = snapshot(build(), "display");
              Object.assign(cardNow, { at, count });
            }
            return toolkit.press("open", { name });
          },
        });
        cardError = () => context.busy ? null : context.error as string | null;
        cardWaits = () => (told.waits = facts.waits) ? pictures.card.trouble("late").message : null;
        const { names: bundles } = step.def, grouped = new Set(Object.values(bundles).flat()), inputNames = [...Object.keys(step.settings), ...Object.keys(bundles), ...Object.keys(ports).filter(name => !grouped.has(name))];
        const taken = (name: string, read: (name: string) => unknown) => Object.hasOwn(step.settings, name) ? config[name] : Object.hasOwn(bundles, name) ? Object.freeze(Object.fromEntries(bundles[name].map(name => [name, read(name)]))) : Object.hasOwn(ports, name) ? read(name) : undefined;
        const arrived = (name: string) => {
          const value = ports[name].value;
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
          return Object.keys(cache?.memory ?? {}).filter(name => name !== ALL);
        };
        const view = (names: () => readonly string[], read: (name: string) => unknown): Results => new Proxy({}, {
          get: (_, name) => typeof name === "string" ? read(name) : undefined,
          has: (_, name) => typeof name === "string" && read(name) !== undefined,
          ownKeys: () => [...new Set(names())],
          getOwnPropertyDescriptor: (_, name) => ({ configurable: true, enumerable: true, value: read(String(name)) }),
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
          at: "", count: 0, serial: stamp, hands, wired, stray: covered.length ? [...stray, ...covered] : stray, gone, refused: refusedBy(step), held: (key: string) => Object.hasOwn(config, key), context, value: (key: string, output: boolean) => output ? one(key) : Object.hasOwn(ports, key) && ports[key].connected ? ports[key].value : config[key] ?? null, kind: (key: string, output: boolean) => saidKind(step, key, output),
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
        const raw = display(given(known, name => taken(name, arrived), context), last);
        const card = toolkit.whole(raw), pieces = card && editorUi ? toolkit.pieces(card) : undefined;
        if (!card && !Array.isArray(raw)) fail("display", "expected a box or an array of widgets");
        const expanded = (widgets: readonly Widget[]) => widgets.map(widget => toolkit.expand(widget, context, sentence));
        const grown = card ? [] : expanded(raw as readonly Widget[]), widgets = snapshot(card ? [card] : toolkit.compose(grown, context), "display");
        const sets = (): Readonly<Record<Side, Set<string>>> => ({ input: new Set(), output: new Set() }), anchors = sets(), seats = sets();
        const sides: Readonly<Record<Side, object>> = { input: { ...shapes, ...step.groups }, output: outputs };
        function anchor(side: Side, key: string, taken = anchors) {
          if (typeof key !== "string" || !Object.hasOwn(sides[side], key) && !(side === "output" && gone.includes(key))) fail("display", "unknown " + side + " " + key);
          if (taken[side].has(key)) fail("display", "duplicate " + side + " anchor " + key);
          taken[side].add(key);
        }
        const previews: Readonly<Record<Side, Map<string, Slot | null>>> = { input: new Map(), output: new Map() };
        const editors = new Map<string, Slot>();
        function collectAnchor(location: Ends) {
          if (!("input" in location || "output" in location))
            fail("ports", "expected an input or output");
          if ("input" in location) anchor("input", location.input as string);
          if ("output" in location) anchor("output", location.output as string);
          if ("at" in location && !(location.at !== undefined && location.at >= 0 && location.at <= 1))
            fail("ports." + (location.input ?? location.output), "expected a position from 0 to 1");
        }
        function place(slot: Slot, ends: Ends) {
          if (slot.element) (slot.element.anchors ??= []).push(ends);
          else {
            const {list, index} = slot;
            list[index] = ui.ports(list[index], ends) as Widget;
          }
        }
        const ids = new Set();
        let elements = 0;
        function bind(binding = "", element: Body) {
          if (!Object.hasOwn(config, binding)) fail("surface", "unknown setting " + binding);
          if (step.fields.has(binding) && !editors.has(binding)) editors.set(binding, { element });
        }
        function accepts(binding: string, type: "string" | "number" | "boolean") {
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
          if (element.rightPress) {
            const { type, name = "" } = element.rightPress;
            if (type !== "hand" && (type !== "action" || !Object.hasOwn(step.def.actions, name)))
              fail("surface", "unknown right press action " + name);
          }
          const action = element.press ?? element.drag;
          if (action) {
            const { type = "", binding = "", name = "", data, input = "" } = action;
            if (type === "hand") {
            } else if (type === "open") {
              if (Object.hasOwn(config, name)) bind(name, element);
            } else if (type === "remove") {
              if (!Object.values(step.groups).some(({ stays, members }) => stays && members.includes(input)))
                fail("surface", input + " is not a row of a list");
            } else if (type === "action" && built(name)) bind(data?.binding, element);
            else if (type === "action" && name === AGAIN) {
              if (!step.def.background) fail("surface", "only an async execute can run again");
            } else if (type === "action") {
              if (!Object.hasOwn(step.def.actions, name)) fail("surface", "unknown action " + name);
            } else {
              bind(binding, element);
              const value = config[binding];
              if (type === "channel" && value !== null && typeof value !== "string") fail("surface", "expected a channel");
              if (["hold","flip","flick"].includes(type) && !accepts(binding, "boolean"))
                fail("surface","expected a boolean setting");
              if (["file", "folder", "target", "device", "learn", "window"].includes(type) && !accepts(binding, "string"))
                fail("surface","expected a string setting");
              if (["slide","scrub"].includes(type) && !accepts(binding, "number"))
                fail("surface","expected a number setting");
              if (!!element.drag !== ["slide","scrub","flick"].includes(type))
                fail("surface","action does not match gesture");
            }
          }
          if (element.edit) {
            const { binding, action } = element.edit;
            if (element.press || element.drag) fail("surface", "choose a press, a drag or typing");
            if (!action?.startsWith("$gemma.hand ")) {
              bind(binding, element);
              if (action !== undefined && !Object.hasOwn(step.def.actions, action)) fail("surface", "unknown action " + action);
            }
            toolkit.openEdit(element, config, refusedBy(step));
          }
          for (const child of element.children ?? []) collectElement(child, depth + 1, drawn || !!element.canvas);
        }
        function collect(list: Widget[], explicit = false) {
          if (!Array.isArray(list)) fail("display", "expected an array of widgets");
          for (const [index, widget] of list.entries()) {
            plain(widget, "widget");
            if (widget.type === "ports") {
              const { ends, widget: inner } = widget as Ported;
              ends.forEach(collectAnchor);
              if (ends.every(ends => ends.input === undefined) && inner.binding && step.fields.has(inner.binding)) editors.set(inner.binding, { list, index });
              collect([inner], true);
              continue;
            }
            if (widget.children) collect(widget.children);
            if (widget.root && (!widget.face || !settled.has(widget.root))) collectElement(widget.root);
            if (widget.face) collectElement(widget.face);
            if (!explicit && widget.binding && step.fields.has(widget.binding) && !editors.has(widget.binding))
              editors.set(widget.binding, { list, index });
            if ("binding" in widget && !Object.hasOwn(config, widget.binding ?? "")) {
              fail("display", "unknown setting " + widget.binding);
            }
            if (widget.action !== undefined && !Object.hasOwn(step.def.actions, widget.action)) fail("display", "unknown action " + widget.action);
            if (widget.type === "textLine") {
              if (!accepts(widget.binding ?? "", "string")) fail("textLine", "expected a string setting");
              if (widget.press) collectElement({ press: widget.press });
            }
            if (widget.type === "textEditor") {
              if (!accepts(widget.binding ?? "", "string"))
                fail("textEditor", "expected a string setting");
              if (!["text", "javascript", "json", "wgsl"].includes(widget.language ?? "text"))
                fail("textEditor", "expected text, javascript, json or wgsl");
            }
            if (widget.source) {
              const { kind, key } = widget.source;
              const fields = kind === "input" ? shapes : outputs;
              if (!Object.hasOwn(fields, key)) fail("display", "unknown " + kind + " " + key);
              if (!explicit) previews[kind].set(key, previews[kind].has(key) ? null : { list, index });
            }
          }
        }
        collect(widgets);
        const drawn = (surface?: Widget) => { if (surface?.root) collectElement(surface.root); };
        drawn(surface);
        if (!card) {
          for (const [key, slot] of editors) {
            if (anchors.input.has(key)) continue;
            const widget = slot.element ? null : slot.list[slot.index];
            if (widget?.type === "ports") Object.assign((widget as Ported).ends[0], { input: key });
            else {
              const ends: { input: string; output?: string } = { input: key };
              if (Object.hasOwn(outputs, key) && !anchors.output.has(key) && !previews.output.has(key)) {
                ends.output = key;
                anchors.output.add(key);
              }
              place(slot, ends);
            }
            anchors.input.add(key);
          }
          for (const side of ["input", "output"] as const) {
            for (const [key, slot] of previews[side]) {
              if (!slot || anchors[side].has(key)) continue;
              place(slot, { [side]: key });
              anchors[side].add(key);
            }
          }
          const free = (port: string) => !anchors.input.has(port), row = (port: string) => ui.ports(step.fields.has(port) ? toolkit.line([], port, context, sentence) : ui.readout({ input: port }), { input: port }) as Widget;
          const groups = Object.entries(step.groups).map(([prefix, { members }]) => [
            ...members.filter(free).map(name => row(name)), ...(free(prefix) ? [toolkit.instruments.addInput(prefix)] : [])]);
          const lost = stray.filter(free).map(row);
          const rest = expanded([...groups, lost].filter(lines => lines.length).map(lines => ui.column(lines) as Widget));
          widgets.push(...toolkit.compose(rest, context, widgets));
          grown.push(...rest);
        }
        if (widgets.length !== 1 && widgets.some(widget => widget.type === "card")) fail("display", "a card must be the whole display");
        const parts = pieces?.parts ?? (editorUi ? toolkit.partsOf(widgets, { config, inputs: shapes, labels: step.labels, groups: step.groups, words: sentence, several: Object.keys(outputs).length > 1, out: (key: string) => step.entry.interface.labels.outputs?.[key] ?? sentence(key) }) : undefined);
        const openEdits = (element: Body) => {
          if (element.edit) toolkit.openEdit(element, config, refusedBy(step));
          element.children?.forEach(openEdits);
        };
        const open = (widget: Widget) => {
          if (widget.root) openEdits(widget.root);
          if (widget.face) openEdits(widget.face);
          if (widget.widget) open(widget.widget);
          widget.children?.forEach(open);
        };
        const own = surface, faces = asked?.parts && apart(frame, "faces", () => asked.parts!.flatMap(ask => {
          const part = parts?.find(({ key }) => key === ask.key);
          const made = part && (pieces ? pieces.piece(part.key, ask.room) : toolkit.alone(toolkit.within(grown, part.path!), ask.room, context));
          if (!made) return [];
          const { widget, least } = made, copy = snapshot(widget, "display");
          open(copy);
          return [{ ...ask, least, widget: copy }];
        }));
        const lines = editorUi && step.doors.length ? apart(frame, "lines", () => step.doors.flatMap(port => {
          if (!Object.hasOwn(shapes, port)) return [];
          const copy = snapshot(pieces ? pieces.line(port) : toolkit.line(grown, port, context, sentence), "display");
          open(copy);
          return [{ port, widget: copy }];
        })) : undefined;
        if (!own) drawn(surface);
        step.layout = { serial: stamp, hands, widgets, surface: own ?? surface, parts, asked, faces, lines, mediaErrors: faults, facts: told, moving: frame?.moving, until: frame?.until, reads: [...reads], results: [...results], recalls: [...recalls], wholes };
      } else if (frame) frame.until = step.layout.until;
      const driven: Record<string, unknown> = Object.create(null);
      for (const key of step.fields) {
        if (step.wired.has(key) && Object.hasOwn(config, key)) {
          const current = input(key);
          driven[key] = buffers.has(current) ? wireValue(current) : lists.open(current);
        }
      }
      const isList = ({ type, optional, union }: Kind): boolean => optional ? isList(optional) : union?.some(isList) ?? ["array", "points"].includes(type);
      const listed = step.listed ??= [shapes, outputs].map(ports => Object.keys(ports).filter(key => isList(ports[key])));
      const counts = [input, result].map((read, side) =>
        Object.fromEntries(listed[side].flatMap((key): (readonly [string, number])[] => {
          const list = read(key) as { readonly length?: number } | null;
          return list?.length === undefined ? [] : [[key, list.length]];
        })));
      const data = { driven, counts };
      const read = ({ kind, key }: { readonly kind: Side; readonly key: string }) => {
        const value = kind === "input" ? input(key) : result(key);
        return lists.isPacked(value) && value.length > 12 ? plural(value.length, "item") : lists.open(value);
      };
      const shape = ({ kind, key }: { readonly kind: Side; readonly key: string }) => (kind === "input" ? shapes : outputs)[key];
      const env = { config, refused: refusedBy(step), read, shape, ...data };
      const widgets = editorUi ? step.layout.widgets.map((widget, i) => toolkit.lower(widget, env, String(i))) : step.layout.widgets;
      if (popup) popup.surface = step.layout.surface;
      const { parts, faces, lines } = step.layout;
      const lowered = faces && apart(frame, "faces", () => faces.map(face => ({ ...face, widget: toolkit.lower(face.widget, env, "~" + face.key) })));
      const rows = lines && apart(frame, "lines", () => lines.map(({ port, widget }) => ({ port, widget: toolkit.lower(widget, env, "=" + port) })));
      return { widgets, popup, parts, faces: lowered, lines: rows, ...data, item: cache?.item, media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } catch (error) {
      const late = troubleOf(error).passing === "late";
      if (frame) frame.late = late;
      return { widgets: [], popup, item: cache?.item, error: late ? undefined : trace(error),
        media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = cardNow = mediaErrors = cardError = cardWaits = undefined;
      step.clockTick = clocks.leave() ? clock.tick : clockTick;
      leave(null);
    }
  }

  return {
    grabbedStarts, letGo, locate, portCap, installUi, mediaError, nodeError, nodeWaits, checked, drawPictures, previewSnapshot, forgetRows, uiAction, withSettings, paintSnapshot, describe,
  };
};
