import type { Ends, Kind, Mesh, Picture, Table, Vector2 } from "../libraries/core/index.ts";
import type { Answer, Asked, Background, Body, Columns, Config, Def, Draft, Drawing, Entry, Face, Fail, Far, Glimpse, Kinds, Line, Media, Pixels, Plan, Point, Results, Rule, Seen, Shared, Sight, Simulation, Source, Span, State, Step, Steps, Strip, Titled, Toolkit, Trouble, Values, View, Wants, Widget } from "./types.ts";

type Surroundings = Shared & Values & Kinds & Media & Steps & {
  readonly background: Background; readonly Simulation: { tickAt(seconds: number, hz: number): number }; seen(step: Step | undefined, sample: Seen | undefined, wants?: Wants): Seen | undefined;
  tidy(sim: Simulation, state: State): void; faultOf(id: string): string | null | undefined; works(step: Step | undefined, sample: Seen | undefined): boolean;
}
interface Shipped { readonly text?: string; readonly build?: (motion: () => object) => Toolkit }
type Side = "input" | "output";
type Bytes = (part: ArrayBufferView) => number;
type Noted = View | ReturnType<Media["pictures"]["blank"]>;
type Lent = readonly [value: null | false | Noted | Mesh, read?: unknown, words?: boolean, pixels?: boolean];
type Medium =
  | readonly [handle: null, data: number | null, told?: unknown, late?: boolean]
  | readonly [handle: false, data: number | null, told?: boolean | string, late?: boolean]
  | readonly [handle: Picture | Mesh, data: readonly [width: number, height: number, format: Sight["format"], bytes: number] | Table<number> | null, told?: string | null, late?: boolean];
interface Loan { readonly number: number; readonly parts: ReadonlySet<number> }
interface Sent extends Pick<Seen, "inputs" | "delayWindow" | "busy" | "item" | "all" | "report" | "preview"> {
  readonly value: Results | null; readonly points?: readonly Point[]; readonly wants: number; readonly error: string | null; readonly waits: boolean; readonly media: readonly number[]; readonly looks: readonly Noted[];
}
interface Request { readonly visible: readonly string[]; readonly now: readonly string[]; readonly inspect?: { readonly from: Source; readonly to: Source } | null; readonly layout?: boolean; readonly picks: readonly number[]; readonly fresh?: boolean; readonly last: number; readonly whole?: boolean }
interface Hand { readonly begin?: boolean; readonly gesture?: string; readonly x?: number; readonly y?: number; readonly dx?: number; readonly dy?: number; readonly binding?: string; path?: unknown; readonly data?: unknown; readonly rules?: { readonly words?: boolean }; [name: string]: unknown }
interface Grab { readonly id: string; settings: Config; start: Config; readonly from: object; readonly dx: number; readonly dy: number; readonly touched: Set<string>; last?: object }
interface Ahead { readonly begin?: boolean; readonly steps: readonly (readonly [name: null, updates: Config] | readonly [name: string, event: Hand])[] }
interface Windows { readonly monitors: readonly unknown[]; readonly open: Table<unknown> }
interface Painting {
  readonly fresh?: boolean; readonly whole?: boolean; readonly tick: number; readonly playhead?: number | null; readonly visible: readonly string[]; readonly media: readonly (readonly [number: number, data: Medium, first: number])[];
  readonly rows: readonly (readonly [id: string, row: readonly [inputs: Results | null, value: Results | null, all: unknown, report: unknown, preview: unknown, points: readonly Point[] | null, window: Span | null, busy: boolean, item: Seen["item"] | null, error: string | null, waits: boolean], numbers: readonly number[], plain: boolean])[];
  readonly motion?: boolean; readonly windows?: Windows; readonly held: readonly string[]; readonly popup?: { readonly node: string; readonly key: string } | null; readonly faces?: Table<readonly Asked[]>; readonly ahead?: Ahead;
}
interface Motion {
  readonly now: number; readonly still: boolean; moving: boolean; tracks?: unknown; view?: unknown; readonly beside?: { faces?: Motion; lines?: Motion }; until?: number; late?: boolean;
}
interface Sheet { readonly pass: number; readonly used: number[]; readonly roots: Body[]; readonly before: readonly Body[]; number(data: unknown, used?: readonly number[]): number }
interface Shown extends Pick<Step, "settings"> {
  readonly step: Step; readonly cache?: Seen; readonly toolkit: Toolkit; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: readonly Asked[]; readonly timeout: Step["displayTimeout"]; readonly text: string;
  readonly used: readonly number[]; readonly roots: readonly Body[]; readonly tracks: unknown; readonly view: unknown; readonly beside: Motion["beside"]; readonly until?: number; readonly moving: boolean;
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
    core: { isList, plural, ui }, toolkit: shippedToolkit, toolkitText, lists, watch, serialize, deserialize, probe, clocks, graph, enter,
    leave, Undrawn, each, retry, buffers, cardTexture, columnsOf, PIECE, written, spelled, spell, posted, unposted, settleAll, settle, trace,
    reason, mapRecord, Print, snapshot, parted, sentence, printLabels, ruleFor, resolveInputs, tabled, hand, spoiled, localValues, regard, buildPlan,
    pictures, items, Simulation, tidy, sameValue, bulk, definitions, bundler, faultOf, background, arriving, wireValue, works, seen, TRACE_SECONDS, excuse, keepLook, mold,
  } = api, fail: Fail = api.fail, plain: Values["plain"] = api.plain;
  const { freezeTree } = lists;
  let toolkit: Toolkit & { locate(stack: string): string }, editorUi = false, motionFrame: Motion | undefined, mediaErrors: Set<string> | undefined, cardError: (() => string | null) | undefined, cardWaits: typeof cardError;
  Object.defineProperty(globalThis, Symbol.for("gemma.ui"), { get: () => toolkit });
  const grabbed = new Map<string, Grab>();
  const letGo = () => grabbed.clear();
  function grabbedStarts() {
    for (const [key, { id }] of grabbed) if (!graph.live.plan.has(id)) grabbed.delete(key);
    return [...grabbed.values()].map(({ start }) => start);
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
    return (stack: string) => stack.replace(/(?:gemma:)?ui\.[jt]s(?:\?gemma=\d+)?:(\d+):/g, (match, n) => {
      const line = Number(n) - 2;
      const file = files.findLast(f => f.start < line);
      return file ? "ui/" + file.name + ":" + (line - file.start) + ":" : match;
    });
  }

  function assembled(source?: Shipped | null) {
    let places: ReturnType<typeof placesIn> | undefined;
    const locate = (stack: string) => /ui\.[jt]s[:?]/.test(stack) ? (places ??= placesIn(source?.text ?? toolkitText?.() ?? ""))(stack) : stack;
    try {
      return { ...(source?.build ?? shippedToolkit as NonNullable<Shipped["build"]>)(() => motionFrame as Motion), locate };
    } catch (error) {
      if (error instanceof Error && typeof error.stack === "string") error.stack = locate(error.stack);
      throw error;
    }
  }

  function mediaError(handle: Picture | Mesh) {
    if (!mediaErrors) fail("mediaError", "only a display can go on without a picture");
    const data: unknown = buffers.get(handle);
    if (!data) fail("resource", "expected a live resource handle");
    const error = data instanceof pictures.Seen || data instanceof Undrawn && data.remote ? pictures.faultOf(handle as Picture)
      : data instanceof Undrawn ? data.failure() : null;
    if (error !== null) mediaErrors.add(error);
    return error;
  }

  const nodeError = () => cardError?.() ?? null, nodeWaits = () => cardWaits?.() ?? null;
  const scrolls = (points: readonly Point[] | undefined, cursor: number) => !!points && points[points.length - 1][0] > cursor - TRACE_SECONDS;
  const sent = { rows: new Map<string, Sent>(), flowing: null as readonly string[] | null, serial: 0, numbers: new WeakMap<object, Loan>(), texts: new Map<string, Loan>(), met: new WeakSet() }, BRIEFLY = 1024;

  const textured = (handle: unknown): handle is Picture => !!(handle as Partial<Picture> | null | undefined)?.texture;
  const inPieces = (item: unknown): boolean => item !== null && typeof item === "object" && (written.has(item) || !((item as readonly unknown[]).length > 1024) &&
    pictures.find(item) >= PIECE && Object.values(item).some(inPieces));

  const UNREAD = "unread", learned = new WeakMap<Def, ReadonlySet<string>>(), nothing: Wants = new Set<string>(), everything: Wants = { has: () => true, size: -1 };
  function wantsOf(step: Step | undefined, whole: boolean | undefined): Wants {
    const kind = step && definitions.get(step.kind);
    return whole ? everything : kind && learned.get(kind) || nothing;
  }

  function learn(asked: readonly (readonly [id: string, names: readonly string[]])[]) {
    for (const [id, names] of asked) {
      const kind = definitions.get(graph.live.plan.get(id)?.kind ?? "");
      if (kind) learned.set(kind, new Set([...learned.get(kind) ?? [], ...names]));
    }
  }

  const isLateError = (error: unknown) => (error as Trouble)?.passing === "late";
  function mediaData(bytes: Bytes, value: Lent[0], read: unknown, words?: boolean): Medium {
    if (value === null) return [null, words ? null : bytes(read instanceof Uint8Array ? read : new Uint8Array(serialize(read))), words ? read : undefined];
    if (value === false) try {
      return read ? [false, bytes(Array.isArray(read) ? spelled.get(read) ?? spell(read) : lists.numbersOf(read as Strip, 0) as Float64Array), Array.isArray(read)] : [false, null, UNREAD];
    } catch (error) {
      return [false, null, trace(error), isLateError(error)];
    }
    if ("handle" in value) {
      const { handle, width, height, format, data, error, note = error } = value as Sight & { readonly error?: string; readonly note?: string | null };
      return [handle, data ? [width, height, format, bytes(data as Pixels)] : null, note, !!error];
    }
    const samples = (data: Columns) => Object.fromEntries(Object.entries(columnsOf(data)).map(([k,v]) => [k,bytes(v)]));
    const data = buffers.get(value);
    if (!read || !data) return [value, null, UNREAD];
    try {
      return [value, samples(data instanceof Undrawn ? data.read() : data as Columns)];
    } catch (error) {
      if (!(data instanceof Undrawn)) throw error;
      return [value, null, trace(error), isLateError(error)];
    }
  }

  const reportOf = (step: Step | undefined, sample: Seen | undefined): unknown => background.report(step, sample) ?? (step?.spread.length ? items.toldBy(step, sample?.previous?.state) : sample?.told) ?? null;
  const lookOf = (step: Step | undefined, sample: Seen | undefined) => !sample || sample.error && !step?.spread.length ? undefined : step?.media.look;

  function ask(rule: Rule, value: unknown) {
    const answer: Answer = { rule, value, verdict: "late" };
    const takes = () => { answer.verdict = true; }, refuses = (error: unknown) => { answer.verdict = { message: trace(error), place: (error as Trouble)?.place }; };
    try {
      const given = rule.asks(value);
      if (rule.waits) (given as Promise<unknown>).then(takes, refuses);
      else takes();
    } catch (error) {
      refuses(error);
    }
    return answer;
  }

  let asked: Answer | undefined;
  function checked(id: string, key: string, text: unknown) {
    const step = graph.live.plan.get(id), rule = step && ruleFor(step.def, key, step.variadic);
    if (!rule) return null;
    if (asked?.rule !== rule || asked.value !== text) asked = ask(rule, text);
    return asked.verdict;
  }

  function verdictsOf({ def: { slow }, settings, variadic, media }: Step): readonly Answer[] {
    if (!slow.length) return [];
    const known = [asked, ...media.verdicts ?? []];
    return media.verdicts = slow.flatMap(([key, rule]) => (variadic[key]?.members ?? [key]).filter(name => Object.hasOwn(settings, name)).map(name =>
      known.find(one => one?.rule === rule && sameValue(one.value, settings[name])) ?? ask(rule, settings[name])));
  }

  function refusalOf(step: Step) {
    const { value, verdict } = verdictsOf(step).find(({ verdict }) => typeof verdict === "object") ?? {};
    if (typeof verdict !== "object" || pictures.shownIn(step.id).list.some(view => "error" in view && view.error)) return null;
    const line = verdict.place && typeof value === "string" && value.split("\n")[verdict.place[0] - 1];
    return line ? verdict.message + "\n" + line.trim() : verdict.message;
  }

  const complaintOf = (step: Step, sample: Seen | undefined) => sample?.error ?? faultOf(step.id) ?? lookOf(step, sample)?.fault ?? refusalOf(step);

  const SHARE = 1 / 8, PAUSE = 500;

  function lookAt(step: Step, { raw, inputs = {}, value }: Seen, report: unknown, { wait, count }: { readonly wait?: boolean; readonly count: number }) {
    const { id, def, settings: config, shapes, media: { look: old } } = step, { preview, connected, names } = def, bundle = bundler(names);
    const basis = [config, shapes, connected, inputs, value, report];
    if (old && !old.late && sameValue(old.basis, basis) || old?.come?.() === false) return;
    const rest = old && !wait ? old.fault && old.late ? PAUSE : old.cost * (sameValue(old.basis[0], config) ? count / SHARE : 1) : 0;
    if (old && clocks.wall() - old.at < rest) return void (old.late = true);
    const open = (specs: Table<Kind>, values: Results) => lists.view(values, (value, name) => hand(specs[name], value));
    const look: { readonly basis: readonly unknown[]; made?: unknown } = { basis }, draft: Draft = { drawn: old?.drawn }, moment = watch.moment ?? { tick: 0, delta: 0, simulationHz: graph.live.hz }, start = probe.on ? probe.now() : 0;
    let fault: string | undefined;
    const frame = enter(step, raw, { clock: moment, draft, look });
    try {
      const made = clocks.within(moment, () => snapshot(preview?.(Object.freeze({
        inputs: bundle(open(step.wants, inputs)), outputs: open(step.outputs, value), config, shapes: bundle(shapes), connected, names, report,
      })) ?? null, "preview", true), () => {});
      if (!lists.settle(def)) spoiled();
      look.made = made;
    } catch (error) {
      lists.settle();
      fault = excuse(draft, error, moment);
      if (isLateError(error)) look.made = old?.made ?? null;
    }
    keepLook(step, frame, fault);
    leave(null);
    if (probe.on) probe.add("preview", id, start);
  }

  const sidesOf = ({ inputs, value, all }: Partial<Seen>) => [["inputs.", inputs, all?.inputs], ["outputs.", value, all?.outputs]] as const;
  function wantedIn(id: string, wants: Wants, sample: Seen, facts: unknown, room: Vector2) {
    const wanted: (readonly [path: string, handle: Picture, room: Vector2])[] = [], rooms = new Map<Picture, Vector2>(), sides = sidesOf(sample);
    const add = (path: string, room: Vector2) => {
      const seen = new Set<Picture>();
      return (handle: Picture | Mesh | Far) => {
        if (!textured(handle) || seen.has(handle)) return;
        const own = rooms.get(handle) ?? room;
        rooms.set(handle, own);
        wanted.push([path + seen.size, handle, own]);
        seen.add(handle);
      };
    };
    for (const [side, ports] of sides) for (const port in ports) if (wants.has(side + port))
      pictures.find(ports === sample.value ? cardTexture(id, ports[port] as Picture) : ports[port], add(side + port + " ", room));
    for (const [side, , every] of sides) for (const port in every) if (wants.has(side + port))
      pictures.find(every[port], add("all " + side + port + " ", pictures.roomFor(every[port].length, room)));
    let count = 0;
    pictures.find(facts, handle => { if (textured(handle)) count++; });
    pictures.find(facts, add("facts ", pictures.roomFor(count, room)));
    return wanted;
  }

  function follow(id: string, whole: boolean | undefined, room: Vector2) {
    const { samples, previews = samples, observed = previews } = graph.live.state, step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, observed.get(id), wants);
    if (sample) pictures.follow(id, wantedIn(id, wants, sample, [reportOf(step, sample), lookOf(step, sample)?.made ?? null], room), !!whole, room, () => follow(id, false, room));
  }

  function drawPictures(visible: readonly string[], picks: readonly number[], whole: boolean | undefined, rooms: Table<Vector2> | null, asked: Parameters<typeof learn>[0]) {
    learn(asked);
    const { samples, previews = samples, observed = previews } = graph.live.state;
    items.pick(picks);
    pictures.sweep();
    const count = visible.filter(id => graph.live.plan.get(id)?.def.preview).length;
    each(visible, id => {
      const step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, observed.get(id), wants), old = sent.rows.get(id);
      if (!step || !sample) return;
      const known = old?.wants === wants.size ? old : null, report = reportOf(step, sample);
      if (step.def.preview && (!sample.error || step.spread.length)) lookAt(step, sample, report, { wait: whole, count });
      const preview = lookOf(step, sample)?.made ?? null;
      const room = rooms ? rooms[id] ?? pictures.TINY : pictures.ROOM;
      if (known && pictures.fits(id, room) && !pictures.late(id) && known.inputs === sample.inputs && known.value === sample.value && known.report === report && known.preview === preview) return;
      follow(id, whole, room);
      for (const [side, ports, before] of [["inputs.", sample.inputs, known?.inputs], ["outputs.", sample.value, known?.value]] as const)
        for (const port in ports) if (ports[port] !== before?.[port] && wants.has(side + port)) pictures.find(ports[port], mold);
    });
    pictures.flush();
    tidy(graph.live, graph.live.state);
  }

  function carried({ from, to }: NonNullable<Request["inspect"]>, samples: ReadonlyMap<string, Seen>) {
    const { plan } = graph.live, step = plan.get(to.node), value = samples.get(from.node)?.value[from.port];
    const [given, taken] = [value, step ? arriving(step, to.port, value) : value].map(value => wireValue(value, plan.get(from.node)?.outputs[from.port]));
    return taken === given ? given : `${given} → ${taken}`;
  }

  function previewSnapshot({visible, now, inspect, layout, picks, fresh, last, whole}: Request) {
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
      for (const group of graph.live.demand(inspect ? [...visible, inspect.from.node] : visible)) {
        for (const step of group) {
          const { id } = step, sample = samples.get(id), value = sample?.value;
          const error = near.has(id) ? complaintOf(step, sample) : sample?.error ?? faultOf(id);
          if (error) errors[id] = error;
          for (const port in value) if (value[port] !== null) flowing.push(id, port);
        }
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
    for (const id of now) {
      const old = sent.rows.get(id), step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, samples.get(id), wants);
      const inputs = sample?.inputs, value = sample?.value ?? null, points = sample?.tracePoints;
      const { delayWindow, item, all, busy = works(step, sample) } = sample ?? {};
      const looks = pictures.shownIn(id), report = reportOf(step, sample), look = lookOf(step, sample), preview = look?.made ?? null;
      const error = step ? complaintOf(step, sample) : null, waits = !!(sample?.passing?.trouble || look?.waits);
      late ||= pictures.late(id) || !!look?.late || !!step && verdictsOf(step).some(({ verdict }) => verdict === "late") || busy && !step?.storage && !step?.def.background && !sample?.job;
      if (old && old.looks.length === looks.list.length && old.looks.every((view, i) => view === looks.list[i]) &&
          old.delayWindow === delayWindow && old.points === points && old.wants === wants.size && old.busy === busy &&
          old.report === report && old.preview === preview && old.error === error && old.waits === waits && sameValue(old.item, item) && sameValue(old.inputs, inputs) &&
          sameValue(old.value, value) && sameValue(old.all, all)) {
        Object.assign(old, { inputs, value, all });
        continue;
      }
      const numbers = new Set<number>(), groups: readonly unknown[] = [inputs ?? null, value, all?.inputs, all?.outputs], parts: readonly unknown[] = [inputs ?? null, value, all, report, preview];
      ports = new Set(groups.flatMap(group => Object.values(group ?? {})));
      const plain = pictures.isLight(report) && pictures.isLight(preview) && ports.values().every(pictures.isLight);
      const lent = (part: unknown, ...how: Lent) => lend(part, numbers, () => how);
      let read = false, pixels = false;
      const text = JSON.stringify(parts, plain ? undefined : function (this: unknown, key: string, item: unknown) {
        if (this === inputs || this === value || this === all?.inputs || this === all?.outputs) {
          const name = (this === inputs || this === all?.inputs ? "inputs." : "outputs.") + key;
          [read, pixels] = [wants.has(name), wants.has(name + " pixels")];
        } else if (this === parts && (item === report || item === preview)) [read, pixels] = [true, wants.has((item === report ? "report" : "preview") + " pixels")];
        if (this === value && read) item = cardTexture(id, item as Picture);
        if (typeof item === "string" && item.startsWith("\0")) return "\0" + item;
        item = lists.solid(item);
        const list = posted(item);
        if (list) {
          const before = this === inputs ? old?.inputs : this === value ? old?.value : null, last = posted(before?.[key] ?? null), ago = last ? last.columns : [];
          return "\0{" + JSON.stringify({ ...list, columns: list.columns.map((each, i) => {
            const column = each as Strip, known = ago[i] && sent.numbers.get(ago[i]);
            if (column.desk && !read) return lent(lists.tokenOf(column), false, null);
            if (known && lists.same(column, ago[i] as Strip)) sent.numbers.set(column, known);
            return lend(column, numbers, parts => [false, Array.isArray(column) && !spelled.has(column) ? thinned(column as unknown as Results, parts) : column]);
          }) }).slice(1);
        }
        if (key !== "" && item !== all && !groups.includes(item) && pictures.isHeavy(item)) {
          const { pieces } = written.get(item as object) ?? {};
          if (pieces) return "\0[" + pieces.map(piece => lent(piece, null, piece, false)) + "]";
          if (!inPieces(item)) return "\0" + lendWhole(item, numbers);
        }
        if (!bulk(item)) return item;
        if (!textured(item)) return "\0" + lent(read ? item : buffers.get(item as Mesh), item as Mesh, read, undefined, pixels);
        const part = read ? looks.parts.get(item) ?? pictures.blank(item) : pictures.blank(item, UNREAD);
        return "\0" + lent(part, part, read, undefined, pixels);
      }).slice(0, -1) + "," + JSON.stringify([points, delayWindow, busy, item, error, waits]).slice(1);
      next.set(id, { inputs, value, points, delayWindow, wants: wants.size, busy, item, all, report, preview, error, waits, plain, text, media: [...numbers], looks: looks.list });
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
        tick: Math.max(0, state.tick), errors,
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

  const sharedRoots = new WeakMap<Body, { readonly copy: Body; readonly number: number; readonly pass: number }>(), LOOKS = ["style", "hover", "active", "armed", "image"];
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

  const AGAIN = "$gemma.again", EDIT = "$gemma.edit", built = (name: string) => Object.hasOwn(toolkit.settingActions, name) && toolkit.settingActions[name];

  function act(step: Step, name: string, values: Hand | null | undefined, tick: number, inputs: () => Results): Config {
    const { id } = step;
    if (name === AGAIN && step.def.background) {
      background.again(id);
      return {};
    }
    const edit = name === EDIT, handler: false | ((event: object) => unknown) = edit ? toolkit.editSetting : built(name) || Object.hasOwn(step.def.actions, name) && step.def.actions[name];
    if (!handler) fail("action", "unknown action " + name);
    clocks.enter(Math.max(0, tick), graph.live.hz);
    const { begin, gesture, x, y, dx = 0, dy = 0 } = values ?? {};
    const came = () => bundler(step.def.names)(lists.view(localValues(inputs(), step.locals, step.wired), (value, key) => tabled(step.wants[key]) ? hand(step.wants[key], value) : lists.open(value)));
    const grip = JSON.stringify([id, name, values?.binding, values?.path, values?.data]);
    let own = grabbed.get(grip);
    if (begin || gesture !== "drag" || !own) {
      const start: Record<string, unknown> = { ...step.settings };
      if (!edit) for (const [key, value] of Object.entries(came())) if (step.wired.has(key) || !Object.hasOwn(start, key)) start[key] = value;
      own = { id, settings: step.settings, start: Object.freeze(start), from: { x, y }, dx, dy, touched: new Set() };
      if (gesture === "drag") grabbed.set(grip, own);
      else grabbed.delete(grip);
    }
    const { start, touched } = own;
    own.last = { dx, dy };
    const event: Hand = { ...values, config: step.settings, start, ...edit && { first: step.def.config[values?.binding ?? ""] } };
    if (!edit) {
      if (event.rules?.words) event.text = toolkit.editedWords(event);
      else if (event.rules && ["type", "drag"].includes(event.gesture ?? "")) event.value = toolkit.editedNumber(event);
      if (event.path !== undefined) event.path = toolkit.readPath(event.path as string).map(part => /^(0|[1-9]\d*)$/.test(part) ? Number(part) : part);
      Object.assign(event, { from: own.from, dx: dx - own.dx, dy: dy - own.dy });
      Object.assign(event, toolkit.hand(event));
      Object.assign(event, { connected: step.def.connected, names: step.def.names });
    }
    Object.values(event).forEach(freezeTree);
    let present: Results | undefined;
    if (!edit) Object.defineProperty(event, "inputs", { get: () => present ??= came(), enumerable: true });
    const updates = mapRecord(handler(Object.freeze(event)) as Config, "action", snapshot);
    if (!edit && (Object.keys(updates).length || !event.dx && !event.dy)) for (const key of touched) if (!Object.hasOwn(updates, key)) updates[key] = own.settings[key];
    const [, seen] = parted(updates, step.def.view);
    step.def.sees({ ...step.def.look, ...seen });
    for (const [key, value] of Object.entries(updates)) {
      if (!Object.hasOwn(step.settings,key)) fail("action","unknown setting " + key);
      if (step.wired.has(key) && Object.hasOwn(step.locals,key) || sameValue(value, step.settings[key])) delete updates[key];
      else touched.add(key);
    }
    for (const other of grabbed.values()) if (other !== own && other.id === id) meet(other, step.settings, updates);
    return updates;
  }

  function settingsFor({ def, settings }: Step, value: unknown, tick: number) {
    if (!def.settingsFor) return {};
    clocks.enter(Math.max(0, tick), graph.live.hz);
    const found = mapRecord(def.settingsFor(freezeTree({ value })) as Config | null ?? {}, "settingsFor", snapshot);
    for (const key in found) if (!Object.hasOwn(settings, key)) fail("settingsFor", "unknown setting " + key);
    return found;
  }

  const BRIEF = 50;
  let held: Step | undefined, foresees = false;
  function steer(id: string, { begin, steps }: Ahead, tick: number) {
    const { cache } = shown.rows.get(id) ?? {};
    if (begin) {
      letGo();
      [held, foresees] = [graph.live.plan.get(id), true];
    }
    if (held?.id !== id || !cache) fail(id, "no sample to draw the control from");
    const { inputs = {} } = cache;
    let step = held;
    for (const [name, event] of steps) held = step = withSettings(step, name === null ? event : act(step, name, event, tick, () => inputs));
    return { step, cache: Object.freeze({ ...cache, inputs: Object.freeze(localValues(inputs, step.locals, step.wired)) }) };
  }

  function foresee({ step, cache }: ReturnType<typeof steer>, tick: number): ReturnType<typeof steer> {
    const { alone } = step;
    if (!foresees || !alone || step.run === graph.live.plan.get(step.id)?.run || cache.all || cache.error || JSON.stringify(step.outputs).includes('"sound"') ||
        pictures.isCarrier(step)) return { step, cache };
    const draft: Draft = {};
    enter(step, undefined, {});
    clocks.enter(tick, graph.live.hz);
    try {
      const value = Object.freeze(watch.limit(() => alone(cache.inputs, null, null, draft) as Results, BRIEF, lists.settle));
      return { step, cache: Object.freeze({ ...cache, value, report: draft.told }) };
    } catch (error) {
      foresees = (error as Trouble)?.code !== "ERR_SCRIPT_EXECUTION_TIMEOUT";
      lists.settle();
      return { step, cache };
    } finally {
      clocks.leave();
      leave(null);
    }
  }

  function withSettings(step: Step, updates: Config): Step {
    if (Object.entries(updates).every(([key, value]) => sameValue(step.settings[key], value))) return step;
    const { id, kind, entry } = step, spec = entry.interface, [plain, look] = parted({ ...step.settings, ...updates }, step.def.view);
    if (!Object.keys(parted(updates, step.def.view)[0]).length) return regard({ ...step }, look);
    const names = new Set(step.def.connected), saved: Record<string, { readonly members: readonly number[]; readonly next: number }> = {};
    for (const [key, { members, stays }] of Object.entries(spec.variadic)) {
      for (const name of members) names.add(name);
      if (!stays) continue;
      const ids = members.map(name => Number(name.slice(key.length)));
      saved[key] = { members: ids, next: Math.max(-1, ...ids) + 1 };
    }
    const { config, locals, inputs, roles, unused } = resolveInputs(kind, plain, [...names], saved);
    if (!sameValue(Object.keys(inputs).sort(), Object.keys(spec.inputs).sort())) fail(id, "the setting changes its ports");
    const next: Entry = { ...entry, look, interface: { ...spec, config, locals, roles, unused } };
    return buildPlan([id], [next], { plan: new Map([[id, step]]) }).get(id) ?? step;
  }

  const showsClock = () => graph.live.plan.values().some(step => step.clockTick !== undefined);

  function joined(text: string) {
    let known = shown.lists.get(text);
    if (!known) {
      const read = JSON.parse(text), numbers: readonly number[] = read.columns ?? read, parts = numbers.map(number => shown.media.get(number));
      shown.lists.set(text, known = [numbers, read.columns ? unposted({ ...read, columns: parts }, parts as Strip[]) : Object.freeze(lists.mark(parts.flat()))]);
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

  function paintSnapshot({fresh, whole, tick, playhead, visible, rows, media, motion, windows, held, popup, faces, ahead}: Painting, blocks: readonly Uint8Array<ArrayBuffer>[]) {
    if (fresh) {
      for (const key of ["rows", "media", "lists", "displays", "parts", "counts"] as const) shown[key].clear();
      shown.dropped = [];
    }
    for (const [number, [handle, data, height, rgba], first] of media) {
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
        shown.media.set(number, data === null ? { desk: true, read() { lacks("points", this); } }
          : height ? settleAll(deserialize(bytes(data)), lentPart) : new Float64Array(bytes(data).buffer));
        continue;
      }
      if (textured(handle)) {
        const about = data as Exclude<typeof data, Table<number>>, samples = about && first !== null ? pictures.samplesOf(about[2], bytes(about[3])) : null, known = shown.media.get(number) as Picture | undefined;
        if (known) {
          const { view } = buffers.get(known) as unknown as Glimpse;
          if (view) Object.assign(view, { data: samples });
          continue;
        }
        const view = about && { handle, room: "", width: about[0], height: about[1], format: about[2], number, data: samples };
        Object.assign(handle, { resourceId: -number });
        buffers.set(handle, new pictures.Seen(view, unread ? null : height as string | null, !!rgba, unread));
      } else buffers.set(handle, data === null ? new Undrawn<Columns>(() => lacks("mesh", handle), 0)
        : Object.fromEntries(Object.entries(data as Table<number>).map(([k,v]) => [k,floats(v)])));
      shown.media.set(number, freezeTree(handle));
    }
    for (const [id, [inputs, value, all, report, preview, tracePoints, delayWindow, busy, item, error, waits], numbers, plain] of rows) {
      const revive = (item: unknown): unknown => {
        if (typeof item === "string") return !item.startsWith("\0") ? item
          : item[1] === "\0" ? item.slice(1) : item[1] === "[" || item[1] === "{" ? joined(item.slice(1))
          : shown.media.get(Number(item.slice(1)));
        if (Array.isArray(item)) return lists.mark(item.map(revive));
        return item && typeof item === "object" ? Object.fromEntries(Object.entries(item).map(([k,v]) => [k,revive(v)])) : item;
      };
      const read = plain ? (item: unknown) => item : revive;
      const ports = (group: Results | null) => plain || !group ? group : Object.fromEntries(Object.entries(revive(group) as Results).map(([port, item]) => [port, pictures.comes(item as Picture) ? null : item]));
      const whole = (item: unknown) => {
        let comes = false;
        pictures.find(item, part => { comes ||= pictures.comes(part as Picture); });
        return comes ? null : item;
      };
      const last = (shown.rows.get(id)?.cache ?? {}) as Results, told: Record<string, unknown> = { inputs: ports(inputs), value: ports(value), all: all ? read(all) : undefined, report: read(report), preview: whole(read(preview)) };
      for (const key in told) told[key] = stays(told[key], last[key]);
      shown.rows.set(id, {
        cache: inputs ? freezeTree({ ...told, tracePoints: tracePoints ?? undefined, delayWindow, busy, item: item ?? undefined, error, waits }) as unknown as Seen : undefined,
        media: numbers,
      });
    }
    if (rows.length && shown.media.size) {
      const used = new Set<number>();
      for (const row of shown.rows.values()) for (const number of row.media) used.add(number);
      for (const number of shown.media.keys()) if (!used.has(number)) shown.media.delete(number);
      for (const [key, [numbers]] of shown.lists) if (!numbers.every(number => used.has(number))) shown.lists.delete(key);
    }
    const cursor = Math.max(tick, Simulation.tickAt(playhead ?? 0, graph.live.hz)) / graph.live.hz;
    const steered = ahead && foresee(watch.limit(() => steer(visible[0], ahead, tick)), tick);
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
      const points = cache?.tracePoints;
      if (points && points.length > 1 && scrolls(points, cursor)) animate = true;
      if (old && !old.moving && old.step === step && old.settings === step.settings && old.cache === cache && old.toolkit === toolkit && sameValue(old.windows, windows) && old.pulled === pulled && old.opened === opened && sameValue(old.asked, asked) &&
          old.timeout === step.displayTimeout && !(old.until !== undefined && old.until <= now)) {
        settling ||= old.until !== undefined;
        return;
      }
      const start = probe.on ? probe.now() : 0;
      const frame: Motion = { now, moving: false, still: motion === false, beside: {}, ...old?.step.kind === step.kind && { tracks: old.tracks, view: old.view, beside: { faces: asked && old.beside?.faces, lines: step.doors.length ? old.beside?.lines : undefined } } };
      const lacking = pictures.missing.length;
      pictures.asked.clear();
      unmet.clear();
      const display = describe(step, cache, tick, cursor, frame, windows, pulled, opened, asked), names = asksOf(id, cache), unread = names.some(name => !name.endsWith(" pixels"));
      if (names.length) asks.push([id, names]);
      waits ||= unread;
      if (unread || pictures.missing.length > lacking || frame.late && old) {
        step.layout = undefined;
        return;
      }
      const moving = frame.moving && display.error === undefined;
      transitioning ||= moving;
      settling ||= frame.until !== undefined;
      if (step.layout?.animation || step.displayTimeout?.waiting) animate = true;
      const sheet: Sheet = { pass, number, used: [], roots: [], before: old?.roots ?? [] };
      const text = JSON.stringify(editorUi && !whole
        ? {
          ...display, widgets: display.widgets.map(widget => shareParts(widget, sheet)),
          popup: display.popup?.surface ? { ...display.popup, surface: shareParts(display.popup.surface, sheet) } : display.popup,
          faces: display.faces?.map(face => ({ ...face, widget: shareParts(face.widget, sheet) })),
          lines: display.lines?.map(line => ({ ...line, widget: shareParts(line.widget, sheet) })),
        } : display);
      painted.push([id, {
        step, settings: step.settings, cache, toolkit, windows, pulled, opened, asked, timeout: step.displayTimeout, text, used: sheet.used, roots: sheet.roots,
        tracks: frame.tracks, view: frame.view, beside: frame.beside, until: frame.until,
        moving: moving || display.error !== undefined || step.clockTick !== undefined || !!step.layout?.animation || !!step.layout?.traced,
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
    const changed: string[] = [], replaced: number[] = [];
    for (const [id, next] of painted) {
      const old = shown.displays.get(id);
      shown.displays.set(id, next);
      if (old?.text === next.text) continue;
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
    const json = '{"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":' + JSON.stringify(prints) + ',"dropped":' + JSON.stringify(dropped) + ',"missing":' + JSON.stringify([...new Set(pictures.missing.splice(0))]) + ',"asks":' + JSON.stringify(asks) + ',"waits":' + waits +
      ',"animate":' + animate + ',"transitioning":' + transitioning + ',"settling":' + settling + ',"awake":' + showsClock() + "}";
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

  function asksOf(id: string, cache: Seen | undefined) {
    const names = new Set(unmet), { report, preview } = cache ?? {}, { asked } = pictures;
    const search = (name: string, part: unknown) => pictures.find(part ?? null, handle => {
      if (asked.has(handle)) names.add(name);
      if (asked.get(handle)) names.add(name + " pixels");
    });
    if (cache && asked.size) for (const [side, ports, every] of sidesOf(cache)) {
      for (const key in ports) search(side + key, [ports[key], every?.[key]]);
    }
    if (asked.size) search("report", report), search("preview", preview);
    return [...names];
  }

  const unknown = new Proxy({}, { get(_, key) { if (typeof key === "string") fail("display", "unknown output " + key); } });
  function given(outputs: object, read: (key: string) => unknown) {
    const all = Object.create(unknown);
    for (const key of Object.keys(outputs)) Object.defineProperty(all, key, { enumerable: true, get: () => read(key) });
    return Object.freeze(all);
  }

  function describe(node: Step | undefined, cache?: Seen, tick = Math.max(0, graph.live.state.tick), cursor = tick / graph.live.hz, frame?: Motion, windows?: Windows, pulled = false, opened: string | null = null, asked?: readonly Asked[]): Described {
    const step = node ?? fail("display", "unknown node"), { settings: config, shapes, outputs, bindings } = step;
    const kindOf = (key: string): Kind | undefined => ruleFor(step.def, key, step.variadic)?.kind ?? step.wants[key];
    const display = step.def.display ?? ((context: object) => toolkit.defaultDisplay(context, kindOf, sentence));
    const busy = cache?.busy ?? works(step, cache);
    const facts: Results & Pick<Seen, "error" | "busy"> = {
      busy, item: cache?.all?.at ?? cache?.item?.[0]?.[0] ?? 0, report: cache?.report ?? reportOf(step, cache), preview: cache?.preview ?? null, error: reason(cache?.error ?? faultOf(step.id)), waits: cache?.waits ?? !!cache?.passing?.trouble,
      windows: { monitors: windows?.monitors ?? [], open: windows?.open[step.id] ?? null }, pulled, opened,
    };
    const popup: Described["popup"] = opened === null ? undefined : { name: opened };
    const input = (name: string) => cache?.inputs?.[name] ?? null;
    const result = (name: string) => cache?.value?.[name] ?? null;
    const whole = (side: "inputs" | "outputs", name: string) => cache?.all?.[side][name] ?? (cache?.item ? [] : [side === "inputs" ? input(name) : result(name)]);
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
    enter(step, undefined, { display: true, cache });
    clocks.enter(tick, graph.live.hz);
    try {
      const window = cache?.delayWindow;
      if (!step.layout || step.layout.moving || !sameValue(step.layout.asked, asked) || step.layout.until !== undefined && frame && step.layout.until <= frame.now || cache?.tracePoints || step.layout.traced || step.layout.animation ||
          (clockTick !== undefined && clockTick !== tick) ||
          (step.layout.tracksDelay && !sameValue(step.layout.window, window)) ||
          Object.entries(step.layout.facts).some(([key, value]) => !sameValue(facts[key], value)) ||
          step.layout.reads.some(([key, value]) => !sameValue(input(key), value)) ||
          step.layout.results.some(([key, value]) => !sameValue(result(key), value)) ||
          step.layout.wholes.some(([side, key, value]) => !sameValue(whole(side, key), value))) {
        const reads = new Map<string, unknown>(), results = new Map<string, unknown>(), wholes: (readonly ["inputs" | "outputs", string, unknown])[] = [];
        const one = (key: string) => {
          const value = result(key);
          results.set(key, value);
          return textured(value) ? cardTexture(step.id, value) : hand(step.outputs[key], value);
        };
        const everyItem = (side: "inputs" | "outputs", key: string) => {
          if (cache?.item && !cache.all?.[side][key]) unmet.add(`${side}.${key} all`);
          const value = whole(side, key);
          wholes.push([side, key, value]);
          return lists.lend(value);
        };
        const ports = Object.fromEntries(
          bindings.map(([key, source]) => [
            key,
            Object.freeze({
              name: key,
              connected: !!source,
              label: step.labels[key],
              shape: shapes[key],
              get value() {
                const value = input(key);
                reads.set(key, value);
                return hand(step.wants[key], value);
              },
              get all() { return everyItem("inputs", key); },
            }),
          ]),
        );
        clockTick = undefined;
        faults = mediaErrors = new Set();
        let tracksDelay = false, animation: Drawing["animation"], surface: Widget | undefined;
        const told: Record<string, unknown> = {};
        const context = Object.freeze({
          config, ports: bundler(step.def.names)(Object.freeze(ports)), outputs: given(outputs, one), allOutputs: given(outputs, key => everyItem("outputs", key)),
          get busy() { return told.busy = facts.busy; },
          get item() { return told.item = facts.item; },
          get report() { return told.report = facts.report; },
          get preview() { return told.preview = facts.preview; },
          get error() { return told.error = facts.error; },
          get windows() { return told.windows = facts.windows; },
          keep(view: unknown, fits: (view: unknown) => boolean) {
            told.pulled = pulled;
            const old = frame?.view, kept = pulled && old !== undefined && fits(old) ? old : view;
            if (frame) frame.view = kept;
            return kept;
          },
          open(name: string, build: () => Widget) {
            told.opened = opened;
            if (name === opened) surface = snapshot(build(), "display");
            return { type: "open", name };
          },
          delayCycle(seconds: number) {
            if (!(seconds > 0 && Number.isFinite(seconds))) fail("delayCycle", "expected a positive period");
            tracksDelay = true;
            if (!window) return null;
            const prior = step.layout?.animation;
            const start = prior && prior.start <= window.start && window.start < prior.end
              ? prior.start : window.start;
            const elapsed = Math.max(0, cursor - start);
            const cycles = Math.ceil((window.until - start) / seconds - 1e-10);
            const remaining = cycles * seconds - elapsed;
            if (remaining < 1e-9) return null;
            animation = { start, end: start + cycles * seconds };
            return { elapsed, remaining };
          },
          trace: cache?.tracePoints ? freezeTree({points:cache.tracePoints, now:cursor, span:TRACE_SECONDS}) : null,
        });
        cardError = () => context.busy ? null : context.error as string | null;
        cardWaits = () => (told.waits = facts.waits) ? pictures.card.trouble("late").message : null;
        const raw = display(context);
        if (!Array.isArray(raw)) fail("display", "expected an array of widgets");
        const expanded = (widgets: readonly Widget[]) => widgets.map(widget => toolkit.expand(widget, context, sentence));
        const grown = expanded(raw), widgets = snapshot(toolkit.compose(grown, context), "display");
        if (!lists.settle(step)) fail("display", "the face of a node must not change a list that it shows. Change a copy, such as [...list]");
        const anchors: Readonly<Record<Side, Set<string>>> = { input: new Set(), output: new Set() };
        const sides: Readonly<Record<Side, object>> = { input: { ...shapes, ...step.variadic }, output: outputs };
        function anchor(side: Side, key: string) {
          if (typeof key !== "string" || !Object.hasOwn(sides[side], key)) fail("display", "unknown " + side + " " + key);
          if (anchors[side].has(key)) fail("display", "duplicate " + side + " anchor " + key);
          anchors[side].add(key);
        }
        const previews: Readonly<Record<Side, Map<string, Slot | null>>> = { input: new Map(), output: new Map() };
        const editors = new Map<string, Slot>();
        function collectAnchor(location: Ends) {
          if (!("input" in location || "output" in location))
            fail("ports", "expected an input or output");
          if ("input" in location) anchor("input", location.input as string);
          if ("output" in location) anchor("output", location.output as string);
          if ("at" in location && !(location.at !== undefined && location.at >= 0 && location.at <= 1))
            fail("ports", "expected a position from 0 to 1");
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
          if (Object.hasOwn(step.locals, binding) && !editors.has(binding)) editors.set(binding, { element });
        }
        function collectElement(element: Body, depth = 0) {
          if (depth > 32 || ++elements > 4096) fail("surface", "element limit exceeded");
          plain(element, "surface element");
          if (element.id !== undefined) {
            if (typeof element.id !== "string" || !element.id.trim()) fail("surface", "expected an element id");
            if (ids.has(element.id)) fail("surface", "duplicate element id " + element.id);
            ids.add(element.id);
          }
          for (const location of element.anchors ?? []) collectAnchor(location);
          if (element.press && element.drag) fail("surface", "choose a press or a drag handler");
          if (element.rightPress) {
            const { type, name = "" } = element.rightPress;
            if (type !== "action" || !Object.hasOwn(step.def.actions, name))
              fail("surface", "unknown right press action " + name);
          }
          const action = element.press ?? element.drag;
          if (action) {
            const { type = "", binding = "", name = "", data, input = "" } = action;
            if (type === "open") {
              if (Object.hasOwn(config, name)) bind(name, element);
            } else if (type === "remove") {
              if (!Object.values(step.variadic).some(({ stays, members }) => stays && members.includes(input)))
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
              if (["hold","flip","flick"].includes(type) && typeof value !== "boolean")
                fail("surface","expected a boolean setting");
              if (["file", "folder", "target", "device", "learn", "window"].includes(type) && typeof value !== "string")
                fail("surface","expected a string setting");
              if (["slide","scrub"].includes(type) && !Number.isFinite(value))
                fail("surface","expected a number setting");
              if (!!element.drag !== ["slide","scrub","flick"].includes(type))
                fail("surface","action does not match gesture");
            }
          }
          if (element.edit) {
            const { binding, action } = element.edit;
            if (element.press || element.drag) fail("surface", "choose a press, a drag or typing");
            bind(binding, element);
            if (action !== undefined && !Object.hasOwn(step.def.actions, action)) fail("surface", "unknown action " + action);
            element.edit = toolkit.openEdit(element.edit, config);
          }
          for (const child of element.children ?? []) collectElement(child, depth + 1);
        }
        function collect(list: Widget[], explicit = false) {
          if (!Array.isArray(list)) fail("display", "expected an array of widgets");
          for (const [index, widget] of list.entries()) {
            plain(widget, "widget");
            if (widget.type === "ports") {
              const { ends, widget: inner } = widget as Ported;
              ends.forEach(collectAnchor);
              if (ends.every(ends => ends.input === undefined) && inner.binding && Object.hasOwn(step.locals, inner.binding)) editors.set(inner.binding, { list, index });
              collect([inner], true);
              continue;
            }
            if (widget.children) collect(widget.children);
            if (widget.root) collectElement(widget.root);
            if (!explicit && widget.binding && Object.hasOwn(step.locals, widget.binding) && !editors.has(widget.binding))
              editors.set(widget.binding, { list, index });
            if ("binding" in widget && !Object.hasOwn(config, widget.binding ?? "")) {
              fail("display", "unknown setting " + widget.binding);
            }
            if (widget.action !== undefined && !Object.hasOwn(step.def.actions, widget.action)) fail("display", "unknown action " + widget.action);
            if (widget.type === "textLine") {
              if (typeof config[widget.binding ?? ""] !== "string") fail("textLine", "expected a string setting");
              if (widget.press) collectElement({ press: widget.press });
            }
            if (widget.type === "textEditor") {
              if (typeof config[widget.binding ?? ""] !== "string")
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
        const free = (port: string) => !anchors.input.has(port), row = (port: string) => ui.ports(ui.readout({ input: port }), { input: port }) as Widget;
        const groups = Object.entries(step.variadic).map(([prefix, { members }]) => [
          ...members.filter(free).map(name => row(name)), ...(free(prefix) ? [toolkit.instruments.addInput(prefix)] : [])]);
        const rest = expanded(groups.filter(lines => lines.length).map(lines => ui.column(lines) as Widget));
        widgets.push(...toolkit.compose(rest, context, widgets));
        grown.push(...rest);
        const parts = editorUi ? toolkit.partsOf(widgets, { config, labels: step.labels, groups: step.variadic, words: sentence, several: Object.keys(outputs).length > 1,
          out: (key: string) => printLabels(step.def.labels({ config, connected: step.def.connected }).outputs, outputs)[key] }) : undefined;
        const openEdits = (element: Body) => {
          if (element.edit) element.edit = toolkit.openEdit(element.edit, config);
          element.children?.forEach(openEdits);
        };
        const open = (widget: Widget) => {
          if (widget.root) openEdits(widget.root);
          if (widget.widget) open(widget.widget);
          widget.children?.forEach(open);
        };
        const own = surface, faces = asked && apart(frame, "faces", () => asked.flatMap(ask => {
          const part = parts?.find(({ key }) => key === ask.key);
          if (!part) return [];
          const { widget, least } = toolkit.alone(toolkit.within(grown, part.path), ask.room, context), copy = snapshot(widget, "display");
          open(copy);
          return [{ ...ask, least, widget: copy }];
        }));
        const lines = editorUi && step.doors.length ? apart(frame, "lines", () => step.doors.flatMap(port => {
          if (!Object.hasOwn(shapes, port)) return [];
          const copy = snapshot(toolkit.line(grown, port, context, kindOf, sentence), "display");
          open(copy);
          return [{ port, widget: copy }];
        })) : undefined;
        if (!own) drawn(surface);
        if (faces || lines) lists.settle(step);
        step.layout = { widgets, surface: own ?? surface, parts, asked, faces, lines, mediaErrors: faults, facts: told, moving: frame?.moving, until: frame?.until, traced: scrolls(cache?.tracePoints, cursor), tracksDelay, window, animation, reads: [...reads], results: [...results], wholes };
      } else if (frame) frame.until = step.layout.until;
      const driven: Record<string, unknown> = Object.create(null);
      for (const key of Object.keys(step.locals)) {
        if (step.wired.has(key) && Object.hasOwn(config, key)) {
          const current = input(key);
          driven[key] = buffers.has(current) ? wireValue(current) : lists.open(current);
        }
      }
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
      const env = { config, read, shape, ...data };
      const widgets = editorUi ? step.layout.widgets.map((widget, i) => toolkit.lower(widget, env, String(i))) : step.layout.widgets;
      if (popup) popup.surface = step.layout.surface;
      const { parts, faces, lines } = step.layout;
      const lowered = faces && apart(frame, "faces", () => faces.map(face => ({ ...face, widget: toolkit.lower(face.widget, env, "~" + face.key) })));
      const rows = lines && apart(frame, "lines", () => lines.map(({ port, widget }) => ({ port, widget: toolkit.lower(widget, env, "=" + port) })));
      return { widgets, popup, parts, faces: lowered, lines: rows, ...data, item: cache?.item, media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } catch (error) {
      lists.settle();
      const late = isLateError(error);
      if (frame) frame.late = late;
      return { widgets: [], popup, item: cache?.item, error: late ? undefined : trace(error),
        media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = mediaErrors = cardError = cardWaits = undefined;
      step.clockTick = clocks.leave() ? tick : clockTick;
      leave(null);
    }
  }

  return {
    grabbedStarts, letGo, locate, portCap, installUi, mediaError, nodeError, nodeWaits, checked, drawPictures, previewSnapshot, forgetRows, act, settingsFor, paintSnapshot, describe,
  };
};
