import { keyboard, shades } from "../libraries/core/internal.ts";
import { cost, gap, hope, reach, type Pulled as Drag, type Reached, type Room } from "./aim.ts";
import type { Color, Ends, Kind, Mesh, Picture, Table, Vector2 } from "../libraries/core/index.ts";
import type { Act, Background, Body, Clock, Config, Drawing, Entry, FaceRequest, Fail, Far, Gesture, Kinds, Line, Media, Plan, Results, Seen, Shared, Simulation, Source, State, Step, Steps, Toolkit, Values, Card } from "./types.ts";

type Surroundings = Shared & Values & Kinds & Media & Steps & {
  readonly radio: import("./types.ts").Radio; readonly groups: ReturnType<typeof import("./groups.ts").default>; readonly background: Background; readonly Simulation: { tickAt(seconds: number, hz: number): number }; seen(step: Step | undefined, sample: Seen | undefined): Seen | undefined;
  tidy(sim: Simulation, state: State): void; faultOf(id: string): string | null | undefined; readWarnings(): boolean; works(step: Step | undefined, sample: Seen | undefined): boolean;
}
interface Shipped { readonly text?: string; readonly build?: (current: () => object) => Toolkit }
type Side = "input" | "output";
interface Viewport {
  readonly density?: number; readonly pixels?: number;
  readonly rate?: number; readonly peer?: number; readonly touch?: number;
  readonly motion?: boolean; readonly windows?: Windows; readonly held?: string; readonly popup?: { readonly node: string; readonly key: string } | null; readonly faces?: Table<FaceRequest>;
}
interface Request { readonly view: Viewport; readonly members?: readonly string[] | null; readonly checks?: readonly string[] | null; readonly channels: readonly string[]; readonly released: readonly number[]; readonly visible: readonly string[] | null; readonly later: readonly string[]; readonly again: readonly string[] | null; readonly inspect?: { readonly from: Source; readonly to: Source; readonly late?: boolean } | null; readonly layout?: boolean; readonly fresh?: boolean; readonly whole?: boolean }
interface Hand { readonly begin?: boolean; readonly gesture?: string; readonly x?: number; readonly y?: number; readonly dx?: number; readonly dy?: number; readonly binding?: string; path?: unknown; readonly data?: unknown; readonly rules?: { readonly words?: boolean }; [name: string]: unknown }
interface Grab { readonly id: string; readonly config: Config; readonly start: Config; readonly from: object; readonly dx: number; readonly dy: number; readonly touched: Set<string> }
interface Pulled { readonly id: string; readonly start: Config; readonly clock: Clock; readonly cache?: Seen; readonly sets: Gesture; readonly from: object; readonly grown: Record<string, string>; readonly base?: number; number?: number }
interface Windows { readonly monitors: readonly unknown[]; readonly open: Table<unknown> }
interface Screen {
  readonly now: number; readonly still: boolean; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: FaceRequest;
}
interface Handle extends Room { readonly name?: string; readonly path?: string; readonly rules?: object; readonly scrubs?: boolean; readonly action?: string; readonly data?: object; readonly size: Vector2 }
interface Aim { readonly to: unknown; readonly handles: readonly Handle[]; readonly zoom: number; readonly beyond: number }
interface Offered {
  readonly hands?: Drawing["hands"];
  readonly screen?: Screen;
  readonly step: Step; readonly sample?: Seen; readonly clock: Clock; readonly memory: Results;
}
interface Motion {
  readonly density?: number; readonly pixels?: number;
  deadline?: number; orders?: number;
  painting?: boolean; area?: number; readonly touch?: number;
  readonly now: number; readonly still: boolean; moving: boolean; tracks?: unknown; views?: unknown[]; lines?: Motion; until?: number; late?: boolean;
}
type Written = number | string;
interface Sheet { readonly used: number[]; lives(number?: number): boolean; number(content: unknown, used?: readonly number[]): number }
interface Told { readonly text: string; readonly used: readonly number[]; readonly looks: Table<Written>; readonly commands?: readonly Written[]; number?: number }
interface Looks { readonly card?: Card; readonly surface?: Card; readonly lines?: readonly Line[] }
interface Shown {
  readonly live?: Step; readonly root?: Seen; readonly revision?: number;
  readonly step: Step; readonly cache?: Seen; readonly toolkit: Toolkit; readonly windows?: Windows; readonly pulled: boolean; readonly opened: string | null; readonly asked?: FaceRequest; readonly timeout: Step["displayTimeout"]; readonly text: string;
  readonly used: readonly number[]; readonly looks: Looks; readonly tracks: unknown; readonly views?: readonly unknown[]; readonly lines: Motion["lines"]; readonly until?: number; readonly moving: boolean; readonly area?: number; readonly touch?: number;
}
interface Described {
  readonly code_error?: { readonly message: string; readonly place?: readonly number[] };
  readonly card?: Card; readonly popup?: { readonly name: string; surface?: Card }; readonly error?: string | null; readonly busy?: boolean; readonly media_error?: string;
  readonly lines?: readonly Line[]; readonly driven?: Results; readonly limits?: Results; readonly counts?: readonly Table<number>[];
}

export default (api: Surroundings) => {
  "use strict";
  const {
    toolkit: shippedToolkit, toolkitText, lists, watch, probe, clocks, graph, enter,
    leave, Undrawn, isUnmade, each, retry, buffers, trace, troubleOf,
    reason, mapRecord, Print, settled, snapshot, sentence, resolveInputs, hand, limited, localValues, buildPlan, within, saidKind,
    pictures, tidy, sameValue, faultOf, background, arriving, wireValue, works, seen, mold, models,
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
    for (const [id, { live }] of turning) if (graph.live.plan.get(id) !== live) turning.delete(id);
    for (const { cache } of [...jobs.values(), ...turning.values()]) kept.push(cache?.inputs, cache?.value, cache?.memory);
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

  function failureOf(handle: Picture | Mesh, room?: Vector2): string | null {
    const data: unknown = buffers.get(handle);
    if (!data) fail("resource", "expected a live resource handle");
    if (data instanceof pictures.Seen || data instanceof Undrawn && data.remote) return pictures.faultOf(handle as Picture, room);
    const error = data instanceof Undrawn ? data.failure() : null;
    return error ?? (isUnmade(data) ? failureOf(data.read(), room) : null);
  }

  function mediaError(handle: Picture | Mesh, room?: Vector2) {
    if (!mediaErrors) fail("mediaError", "only a display can go on without a picture");
    const error = failureOf(handle, room);
    if (error !== null) {
      const cache = watch.node?.cache;
      pictures.find([cache?.inputs, cache?.value], part => {
        if (part === handle) mediaErrors!.add(error);
      });
    }
    return error;
  }

  const nodeError = () => cardError?.() ?? null, nodeWaits = () => cardWaits?.() ?? null;
  let lastFlow: readonly string[] | null = null;

  function memoryOf(step: Step, sample: Seen): Results {
    const report = background.job(step.id)?.report ?? sample.report;
    const curve = sample.curve;
    return report || curve ? { ...report, ...curve && { curve: sample.curve } } : nothingHeld;
  }
  const nothingHeld: Results = Object.freeze({});

  const refusedBy = ({ entry }: Step) => entry.interface.refused ?? {};
  function fieldValue(step: Step, key: string, config: Config) {
    const { local } = step.def;
    if (local && Object.hasOwn(local.defaults, key) && !Object.hasOwn(step.wants, key) && !Object.hasOwn(step.args, key)) return local.node[key];
    return config[key];
  }
  const startsEmpty = (step: Step, key: string) => (step.def.local?.defaults ?? step.def.defaults)[key]?.free;
  const savedValue = (step: Step, key: string) => Object.hasOwn(refusedBy(step), key) ? refusedBy(step)[key].value : fieldValue(step, key, step.config);
  const complaintOf = (step: Step, sample: Seen | undefined, { list } = pictures.shownIn(step.id)) => sample?.error ?? faultOf(step.id) ??
    (step.entry.interface.refused && !list.some(view => "error" in view && view.error) ? Object.values(step.entry.interface.refused)[0]?.message : null) ?? null;

  const counted = (value: unknown) => Array.isArray(value) || lists.isPacked(value) || lists.isTable(value) || lists.isColumn(value);
  function countsOf(step: Step, root?: Seen) {
    if (!root) return;
    const isList = ({ type, optional, union }: Kind): boolean => optional ? isList(optional) : union?.some(isList) ?? ["array", "points"].includes(type);
    step.listed ??= [step.shapes, step.outputs].map((ports, side) =>
      Object.entries(ports).flatMap(([key, kind]) => {
        const list = side === 0 && kind.type === "any" ? step.wants[key] : kind;
        return isList(list) ? [{ key, list: list.optional ?? list }] : [];
      }));
    let counts: Record<string, number>[] | undefined;
    for (const [side, ports] of step.listed.entries()) {
      const values = side === 0 ? root.inputs : root.value;
      for (const { key, list } of ports) {
        if (side === 0 && !step.wired.has(key)) continue;
        const value = values?.[key];
        if (!counted(value)) continue;
        if (list.union?.some(part => part.type === "vector" && (part.length === undefined || part.length === value.length)) && lists.asVector(value)) continue;
        (counts ??= [Object.create(null), Object.create(null)])[side][key] = value.length;
      }
    }
    return counts;
  }

  function wantedIn(sample: Seen, facts: unknown) {
    const wanted: (readonly [path: string, handle: Picture, room: Vector2, local: boolean])[] = [], rooms = new Map<Picture, Vector2>(), sides = [["inputs.", sample.inputs], ["outputs.", sample.value]] as const;
    const add = (path: string, room: Vector2, local = false) => {
      if (api.groups.away("")) room = [Math.min(room[0], 160), Math.min(room[1], 96)];
      const seen = new Set<Picture>();
      return (value: Picture | Mesh | Far) => {
        const handle = pictures.isPicture(value) ? value : models.get(value);
        if (!handle || seen.has(handle)) return;
        const own = rooms.get(handle) ?? room;
        rooms.set(handle, own);
        wanted.push([path + seen.size, handle, own, local || value !== handle]);
        seen.add(handle);
      };
    };
    for (const [side, ports] of sides) for (const port in ports)
      pictures.find(ports[port], add(side + port + " ", pictures.ROOM));
    let count = 0;
    pictures.find(facts, handle => { if (pictures.isPicture(handle) || models.has(handle)) count++; });
    pictures.find(facts, add("facts ", pictures.roomFor(count), true));
    return wanted;
  }

  interface Following {
    readonly near: Set<string>; readonly active: Map<string, Set<string>>; readonly faults: Record<string, string>; readonly blaming: Set<string>;
    readonly pending: Changes; readonly source?: State["observed"];
  }
  class Changes extends Set<string> {
    notified = false;
    override add(id: string) {
      this.notified = true;
      return super.add(id);
    }
    watch(id: string) { super.add(id); }
  }
  let audience: readonly string[] = [], watched: readonly string[] = [], sight = new Set<string>(), following: Following | undefined;

  function drawPictures(visible: readonly string[], whole: boolean | undefined) {
    const { samples, previews = samples, observed = previews } = graph.live.state;
    pictures.sweep();
    if (whole) each(visible, id => {
      const step = graph.live.plan.get(id), sample = seen(step, observed.get(id));
      if (!step || !sample) return;
      const memory = memoryOf(step, sample);
      pictures.follow(id, wantedIn(sample, Object.values(memory)), true, () => {});
      for (const ports of [sample.inputs, sample.value]) for (const key in ports) pictures.find(ports[key], mold);
    });
    pictures.flush();
    tidy(graph.live, graph.live.state);
  }

  function carried({ from, to, late }: NonNullable<Request["inspect"]>, samples: ReadonlyMap<string, Seen>) {
    const { plan, state } = graph.live, step = plan.get(to.node);
    const value = late ? state.late.get(from.node)?.[from.port] : samples.get(from.node)?.value?.[from.port];
    const [given, taken] = [value, step ? arriving(step, to.port, value) : value].map(column =>
      wireValue(column, plan.get(from.node)?.outputs[from.port]));
    return taken === given ? given : `${given} → ${taken}`;
  }

  const offered = new Map<number, Offered>(), pressed = new Map<string, number>();
  let latest = 0;
  function previewSnapshot({view, checks, members, visible, again, later, inspect, channels, layout, fresh, whole, released}: Request) {
    const { state, plan } = graph.live, source = state.observed ?? state.previews, samples = source ?? state.samples;
    for (const key of released) offered.delete(key);
    if (visible) {
      audience = visible;
      watched = members ? [...visible, ...members] : visible;
    }
    const previous = sight;
    if (visible && !layout) sight = new Set(visible);
    if (!layout && (visible || viewport?.held && viewport.held !== view.held)) hideOutside(new Set(audience), view.held);
    if (fresh) lastFlow = null;
    api.readWarnings();
    if (!again || !following || state.changed !== following.pending || source !== following.source) following = undefined;
    const near = following?.near ?? new Set(audience), active = following?.active ?? new Map<string, Set<string>>();
    const faults: Record<string, string> = following?.faults ?? Object.create(null), blaming = following?.blaming ?? new Set<string>();
    const repaint = new Set(again), skipped = new Set(later), pending = state.changed = new Changes();
    let steps: readonly Step[], now: readonly string[];
    if (following) {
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
      const ids = inspect ? [...watched, inspect.from.node] : watched;
      steps = layout ? [] : checks ? [...new Set([...ids, ...checks])].map(id => plan.get(id)).filter(step => step !== undefined) : graph.live.visible(ids);
      now = skipped.size ? audience.filter(id => !skipped.has(id)) : audience;
      drawPictures(now, whole);
    }
    const sent: string[] = [], delivered = following && sent;
    let flow = !following && !layout;
    for (const step of steps) {
      const { id } = step, sample = samples.get(id), value = sample?.value;
      const views = near.has(id) ? pictures.shownIn(id) : undefined;
      if (views?.blames.length) blaming.add(id);
      else blaming.delete(id);
      const error = views ? complaintOf(step, sample, views) : sample?.error ?? faultOf(id);
      if (error) faults[id] = error;
      else delete faults[id];
      if (error || step.timeout || sample?.late || sample?.passing) pending.watch(id);
      const ports = active.get(id) ?? new Set<string>();
      for (const port in step.outputs) {
        const open = value?.[port] !== undefined;
        if (ports.has(port) === open) continue;
        if (open) ports.add(port);
        else ports.delete(port);
        flow = true;
      }
      if (!following) active.set(id, ports);
    }
    let errors = blaming.size ? Object.assign(Object.create(null), faults) : faults;
    for (const id of blaming) for (const { by, error } of pictures.shownIn(id).blames)
      if (by && error && (!near.has(by) || !pictures.shownIn(by).list.some(view => "error" in view && view.error))) errors[by] ??= error;
    const flowing: string[] = [];
    if (flow) for (const [id, ports] of active) for (const port of ports) flowing.push(id, port);
    const prior = lastFlow, steady = !flow || prior?.length === flowing.length && flowing.every((name, i) => name === prior[i]);
    const painted = drawLive(now.filter(id => !api.groups.away(plan.get(id)?.entry.owner ?? "")), view, !!fresh, !!whole, !!layout, sent, previous);
    if (!view.rate) for (const id of queue.keys()) pending.watch(id);
    const failuresOf = (id: string) => {
      const step = shown.displays.get(id)?.step;
      return step && pictures.failures.get(step);
    };
    for (const id of delivered?.length ? new Set([...now, ...delivered]) : now) {
      const failures = failuresOf(id);
      if (!failures) continue;
      pending.watch(id);
      for (const [by, error] of failures) if (!near.has(by) || !failuresOf(by)?.has(by)) {
        if (errors === faults) errors = Object.assign(Object.create(null), faults);
        errors[by] ??= error;
      }
    }
    if (!steady) lastFlow = flowing;
    following = !whole && !layout && !checks && state.changed === pending ? { near, active, faults, blaming, pending, source } : undefined;
    if (!following) state.changed = undefined;
    const report = JSON.stringify({ selected: delivered, more: delivered ? [] : sent.filter(id => !near.has(id)), errors,
      sample: inspect ? carried(inspect, samples) : undefined,
      channels: Object.fromEntries(channels.map(name => {
        const value = api.radio.sample(name);
        return [name, value == null ? undefined : wireValue(value)];
      })),
      flowing: steady ? undefined : flowing, late: pending.notified || queue.size > 0, ...progress(),
    });
    const json = report.slice(0, -1) + ',"cards":' + (typeof painted === "string" ? painted : painted.json) + "}";
    return typeof painted === "string" ? json : { json, blocks: painted.blocks };
  }

  const progress = () => ({
    touch: viewport?.touch ?? 0,
    behind: Object.fromEntries([...new Set([...queue.keys(), ...jobs.keys()])].map(id => [id, shown.displays.get(id)?.touch ?? 0])),
    left: [...hurried.keys()],
  });

  function landed(released: readonly number[]) {
    pictures.heard();
    for (const key of released) offered.delete(key);
    const ids = full || !viewport ? [] : [...jobs].filter(([, job]) => job.frame.painting && !api.groups.away(job.live.entry.owner)).map(([id]) => id);
    each(ids, id => {
      queue.delete(id);
      drawOne(id);
    });
    catchUp();
    const selected: string[] = [], painted = paintSnapshot(viewport ?? { motion: false }, false, false, selected);
    completed.clear();
    startNext(ids);
    for (const id of selected) following?.pending.watch(id);
    const json = JSON.stringify({ selected, more: [], errors: {}, channels: {}, late: queue.size > 0, ...progress() }).slice(0, -1) + ',"cards":' + (typeof painted === "string" ? painted : painted.json) + "}";
    return typeof painted === "string" ? json : { json, blocks: painted.blocks };
  }

  const turning = new Map<string, DrawingJob>();
  function page(ids: readonly string[], room: number | null, begins: boolean) {
    const own = viewport, ready = [...completed], end = clocks.wall() + (room ?? 0), view: Viewport = { pixels: own?.pixels, peer: own?.peer, touch: own?.touch };
    const { plan } = graph.live, near = new Set([...sight, ...audience]), selected: string[] = [], more: string[] = [], late: string[] = [], sent: string[] = [];
    const wants = (id: string) => {
      const live = plan.get(id);
      return !!live && !api.groups.away(live.entry.owner) && !hurried.has(id) && (near.has(id) ? !shown.displays.has(id) : turning.has(id) || isStale(id, view));
    };
    if (begins || room === null) turning.clear();
    completed.clear();
    viewport = view;
    paging = true;
    if (room === null) {
      const old = ids.filter(wants);
      for (const id of old) jobs.delete(id);
      drawAll(old);
      for (const id of old) for (const entries of [queue, jobs]) entries.delete(id);
      selected.push(...ids);
    } else {
      let drew = false;
      each(ids, id => {
        if (drew && clocks.wall() >= end) return void more.push(id);
        if (!wants(id)) return void selected.push(id);
        if (near.has(id)) {
          turning.delete(id);
          return void late.push(id);
        }
        drew = true;
        const started = turning.get(id);
        if (started) jobs.set(id, started);
        else jobs.delete(id);
        turning.delete(id);
        drawOne(id, end);
        const job = jobs.get(id);
        if (job) turning.set(id, job);
        (job ? late : selected).push(id);
        for (const entries of [queue, jobs]) entries.delete(id);
      });
    }
    pictures.flush();
    const painted = paintSnapshot(view, false, false, sent);
    viewport = own;
    paging = false;
    completed.clear();
    for (const [id, job] of ready) completed.set(id, job);
    hideOutside(near, own?.held);
    for (const id of sent) following?.pending.watch(id);
    const json = JSON.stringify({ selected, more: [...more, ...late], errors: {}, channels: {}, late: false, ...progress() }).slice(0, -1) + ',"cards":' + (typeof painted === "string" ? painted : painted.json) + "}";
    return typeof painted === "string" ? json : { json, blocks: painted.blocks };
  }

  const shown = {
    displays: new Map<string, Shown>(), hidden: [] as string[],
    parts: new Map<unknown, number>(), counts: new Map<number, { readonly content: unknown; readonly used: readonly number[]; count: number }>(), dropped: [] as number[], serial: 0,
  };

  function release(used: readonly number[]) {
    for (const part of used) {
      const entry = shown.counts.get(part);
      if (!entry || --entry.count) continue;
      shown.counts.delete(part);
      shown.parts.delete(entry.content);
      if (entry.content instanceof Print) pictures.unprint(entry.content);
      shown.dropped.push(part);
      release(entry.used);
    }
  }

  function hideOutside(visible: Set<string>, held?: string) {
    for (const [id, { step, used }] of shown.displays) {
      if (visible.has(id) || id === held || step.layout?.facts.density === undefined) continue;
      shown.displays.delete(id);
      shown.hidden.push(id);
      const live = graph.live.plan.get(id);
      if (live && live.layout === step.layout) live.layout = undefined;
      step.layout = undefined;
      pictures.leave(id);
      release(used);
    }
  }

  function forgetRows(next: Plan, away?: ReadonlySet<string>) {
    following = undefined;
    const { plan } = graph.live, stays = (id: string) => {
      const step = next.get(id), old = plan.get(id);
      return step && step.kind === old?.kind && step.entry.owner === old.entry.owner && !away?.has(step.entry.owner ?? "");
    };
    for (const pending of [queue, jobs, completed, turning, hurried]) for (const id of pending.keys()) if (!stays(id)) pending.delete(id);
    for (const [key, { step }] of offered) if (!stays(step.id)) offered.delete(key);
    for (const held of [grabbed, pulls]) for (const [key, { id }] of held) if (!stays(id)) held.delete(key);
    for (const known of [pictures.rows, shown.displays]) for (const id of known.keys()) if (!stays(id)) pictures.leave(id);
    pictures.sweep();
    for (const id of pressed.keys()) if (!stays(id)) pressed.delete(id);
    for (const [id, { used }] of shown.displays) {
      if (stays(id)) continue;
      shown.displays.delete(id);
      shown.hidden.push(id);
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
    if (!face || face.step.id !== step.id) return;
    const began = face.step.def.local !== step.def.local, again = began || key <= (pressed.get(step.id) ?? 0);
    if (began && face.clock.tick >= 0) return;
    if (face.hands && !began && (!again || sameValue(step.locals, face.step.locals))) return { clock: face.clock, cache: face.sample, hands: face.hands };
    screen ??= face.screen ?? null;
    if (!screen) return;
    const clock = began && !api.groups.away(step.entry.owner) ? api.groups.clock(step.entry.owner) : face.clock;
    const basis: Step = { ...(again ? step : face.step), layout: undefined, clockTick: undefined };
    const { state } = graph.live, current = again && !api.groups.away(step.entry.owner) && api.groups.clock(step.entry.owner).tick === clock.tick ? seen(step, (state.observed ?? state.samples).get(step.id)) : undefined;
    const sample = began ? current ?? face.sample : face.sample, cache = sample && {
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
  const unchanged = <T>(value: T) => value;
  const byName = { key: unchanged, slot: unchanged, present: unchanged, store: unchanged, shifted: false };

  function rowSlots(step: Step) {
    if (!Object.keys(step.groups).length) return byName;
    const saved = new Map<string, string>(), shown = new Map<string, string>();
    for (const [group, { beside = [], members }] of Object.entries(step.groups)) {
      members.forEach((member, i) => {
        if (member === group + i) return;
        for (const base of [group, ...beside]) {
          const slot = base + i, name = base + member.slice(group.length);
          saved.set(slot, name);
          shown.set(name, slot);
        }
      });
    }
    if (!saved.size) return byName;
    const key = (name: string) => saved.get(name) ?? name;
    const slot = (name: string) => shown.get(name) ?? name;
    const present = <T>(record: Table<T>) => Object.fromEntries(Object.entries(record).map(([k, value]) => [slot(k), value]));
    const bind = (act: Act): Act => ({
      ...act,
      ...act.binding && { binding: key(act.binding) },
      ...act.data?.binding && { data: { ...act.data, binding: key(act.data.binding) } },
      ...act.sets && { sets: act.sets.map(key) },
    });
    const place = (body: Body): Body => {
      const next = { ...body };
      for (const at of ["edit", "words", "press", "drag", "rightPress", "scroll"] as const) {
        const act = body[at] as Act | undefined;
        if (act) next[at] = bind(act);
      }
      if (body.anchors) next.anchors = body.anchors.map(end => end.input ? { ...end, input: key(end.input) } : end);
      if (body.port?.input) next.port = { ...body.port, name: key(body.port.name) };
      if (body.shows?.input && body.shows.port) next.shows = { ...body.shows, port: key(body.shows.port) };
      if (body.children) next.children = body.children.map(place);
      return next;
    };
    const store = (card: Card): Card => ({ ...card, root: place(card.root), ...card.face && { face: place(card.face) } });
    return { key, slot, present, store, shifted: true };
  }

  function handed(step: Step, name: string, values: Hand, screen: Screen | null, made?: Config) {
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
    const picked = Array.isArray(values.exact) && { [Symbol.for("gemma.picked")]: values.exact };
    const event = freezeTree({ x, y, dx, dy, from: own.from, held, shift, ...picked, ...(value !== undefined || pixels !== undefined) && { value }, ...cell }), handler = own.sets, updates: Record<string, unknown> = Object.create(null);
    const play = Symbol.for("gemma.play"), act = Reflect.get(handler, play);
    if (act !== undefined) Reflect.set(updates, play, typeof act === "function" ? act(event) : act);
    clocks.enter(own.clock);
    handNow = { fine, zoom };
    try {
      const edits = typeof handler === "function" ? within(step, () => handler(event)) : handler;
      if (edits === undefined) return updates;
      if (edits instanceof Promise) {
        edits.catch(() => {});
        fail("display", "a mouse handler must return edits synchronously");
      }
      plain(edits, "mouse handler");
      const sets = Object.entries(edits), rows = rowSlots(step);
      if (!sets.length && step.def.background) background.again(step.id);
      for (const [key, set] of sets) {
        if (typeof set === "function" && typeof handler === "function") fail("display", "return input values from a single mouse callback");
        const group = Object.hasOwn(groups, key) ? groups[key] : undefined;
        const last = group?.members.at(-1), place = group ? own.grown[key] ??= key + (last === undefined ? 0 : Number(last.slice(key.length)) + 1) : rows.key(key);
        if (wired.has(place)) continue;
        const asks = typeof set === "function", given: unknown = asks ? within(step, () => set(event)) : set;
        if ((asks || group) && given === undefined) continue;
        const kind = step.slots[place]?.kind ?? group?.shape ?? fail("display", "unknown name " + place);
        const next = given === undefined ? undefined : limited(kind, snapshot(given, key));
        if (next === undefined || !sameValue(next, made && Object.hasOwn(made, place) ? made[place] : savedValue(step, place))) updates[place] = next;
      }
    } finally {
      if (step.def.local && typeof handler === "function") {
        step.def.local.revision++;
        step.def.local.edited = true;
        if (step.def.local.memory) {
          step.def.local.memory = step.def.local.hidden;
          api.remembers(step);
        }
        api.groups.wake(id);
      }
      handNow = undefined;
    }
    return updates;
  }

  const TRIES = 4000;
  function rehearsed<T>(step: Step, run: () => T): T {
    const node = step.def.local?.node, held = node && { ...node };
    try {
      return run();
    } finally {
      if (node) {
        for (const key of Object.keys(node)) if (!Object.hasOwn(held!, key)) Reflect.deleteProperty(node, key);
        Object.assign(node, held);
      }
    }
  }

  function aim(step: Step, key: string, { to, handles, zoom, beyond }: Aim, screen: Screen | null) {
    const { kind } = step.slots[key] ?? fail("action", "unknown setting " + key), held = savedValue(step, key), late = () => tries > (gains ? TRIES : 5 * TRIES);
    let goal: unknown, gains = false, tries = 0;
    try {
      goal = to === null && (kind.optional || startsEmpty(step, key)) ? null : api.checkedValue(kind.optional ?? kind, to, key, "input");
      if (goal !== null && gap(limited(kind, goal), goal)) return { refused: "That value is outside the control's limits." };
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      return { refused: trace(error).split("\n")[0] };
    }
    if (!handles.length || goal === null && held == null) return { goal, was: 0 };
    const tinted = (value: unknown) => {
      const { origin, ...axes } = Object(value) as Record<string, readonly number[] | undefined>;
      if (Array.isArray(origin) && axes.x) return [origin, ...[axes.x, axes.y, axes.z].map(axis => {
        const long = Math.hypot(...axis ?? []);
        return long ? [long, ...axis!.map(part => part / long)] : axis;
      })];
      if (!Array.isArray(value) || !api.colored(kind)) return value;
      const { hue, saturation, value: bright } = shades.split(value as unknown as Color), turn = 2 * Math.PI * hue;
      return [saturation * Math.cos(turn), saturation * Math.sin(turn), bright, value[3] ?? 1];
    };
    const wish = tinted(goal), was = gap(held, goal) && gap(tinted(held), wish), named = handles.find(({ name }) => name), face = named && offeredHands(step, named.name!, screen);
    const ways = handles.flatMap((handle, at) => {
      const { name, drags, path = "", rules, scrubs, size, action, data } = handle, sets = name === undefined ? undefined : face?.hands.get(name);
      if (name !== undefined && !toolkit.controlsOf(sets).includes(key)) return [];
      const others = typeof held !== "number" ? [] : toolkit.controlsOf(sets).filter(own => own !== key && Object.hasOwn(step.slots, own) && !step.wired.has(own) && typeof savedValue(step, own) === "number");
      const measured = (value: unknown) => gap(value, goal) && gap(tinted(value), wish);
      const attempt = ({ press, way, fine }: Drag) => {
        tries++;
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
            return limited(kind, snapshot(toolkit.editField({ config: start, start, binding: key, path, rules, gesture: "drag", ...slid(), fine: by, first: step.slots[key].value, kind })[key], key));
          }
          const set = typeof sets === "function" ? undefined : sets[key];
          if (set === undefined && typeof sets !== "function" && !drags && goal === null) return null;
          const told = (held: boolean): unknown => {
            const event = freezeTree({ x, y, dx, dy, from: { x: press[0], y: press[1] }, held, shift: slow });
            if (typeof sets === "function") return rehearsed(step, () => (sets(event) as Config | undefined)?.[key]);
            return typeof set === "function" ? set(event) : set;
          };
          const last = drags ? told(false) : undefined, given = last === undefined ? told(true) : last;
          return given === undefined ? own : limited(kind, snapshot(given, key));
        };
        handNow = { fine: by, zoom };
        try {
          const off = within(step, () => measured(made(key)));
          gains ||= off < was;
          return { off, spill: within(step, () => others.reduce((sum, other) => sum + gap(made(other), savedValue(step, other)), 0)) };
        } catch {
          return { off: Infinity, spill: 0 };
        } finally {
          handNow = undefined;
        }
      };
      return [{ at, handle, attempt }];
    });
    if (face) clocks.enter(face.clock);
    const hopes = new Map(ways.length > 1 ? ways.map(way => [way, hope(way.attempt, way.handle)]) : []);
    gains = false;
    let best: Reached & { readonly at: number } | undefined;
    for (const { at, handle, attempt } of ways.toSorted((a, b) => hopes.get(a)! - hopes.get(b)!)) {
      const found = reach(attempt, handle, was, late);
      if (found && (!best || cost(found) < cost(best))) best = { ...found, at };
      if ((best && !cost(best)) || late()) break;
    }
    return { goal, was, best: best && Number.isFinite(best.off) ? best : undefined };
  }

  function partly(step: Step, key = ""): Config {
    const first = fieldValue(step, key, step.config), held = savedValue(step, key);
    if (first !== step.config[key] && first === held) return { ...step.config, [key]: snapshot(first, key) };
    if (held === first || !Array.isArray(first) || !Array.isArray(held)) return step.config;
    return { ...step.config, [key]: first.map((part, i) => typeof held[i] === typeof part ? held[i] : part) };
  }

  const AGAIN = "$gemma.again", EDIT = "$gemma.edit", built = (name: string) => Object.hasOwn(toolkit.fieldActions, name) && toolkit.fieldActions[name];

  function uiAction(step: Step, name: string, values: Hand | null, screen: Screen | null) {
    if (name.startsWith("$gemma.hand ") && Array.isArray(values?.earlier)) {
      let current = step, fault: { readonly error: unknown } | undefined;
      const all: Record<string, unknown> = Object.create(null);
      for (const move of [...values.earlier, values]) try {
        const changed = handed(current, name, move, screen, all);
        Object.assign(all, changed);
        current = withEdits(current, changed) ?? current;
        fault = undefined;
      } catch (error) { fault = { error }; }
      if (current !== step && step.def.local) step.def.create(step.entry.interface.values ?? {}, step.def.local);
      const changes = Reflect.ownKeys(all).length > 0;
      if (fault && !changes) throw fault.error;
      if (changes) pressed.set(step.id, latest);
      return all;
    }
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
    const edit = name === EDIT, handler: false | ((event: object) => unknown) = edit ? toolkit.editField : built(name);
    if (!handler) fail("action", "unknown action " + name);
    clocks.enter(clock);
    const { begin, gesture, x, y, dx = 0, dy = 0 } = values ?? {}, config = edit ? partly(step, values?.binding) : step.config;
    const grip = JSON.stringify([id, name, values?.binding, values?.path, values?.data]);
    let own = grabbed.get(grip);
    if (begin || gesture !== "drag" || !own) {
      const start: Record<string, unknown> = { ...config };
      own = { id, config: step.config, start: Object.freeze(start), from: { x, y }, dx, dy, touched: new Set() };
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
    const updates = edit && values?.binding && !values.path && values.text === "" && startsEmpty(step, values.binding)
      ? { [values.binding]: undefined }
      : mapRecord(within(step, () => handler(Object.freeze(event))) as Config, "action", snapshot);
    if (!edit && (Object.keys(updates).length || !event.dx && !event.dy)) for (const key of touched) if (!Object.hasOwn(updates, key)) updates[key] = own.config[key];
    for (const key of Object.keys(updates)) {
      if (!Object.hasOwn(step.config, key)) fail("action", "unknown setting " + key);
      const value = updates[key] = limited(step.slots[key].kind, updates[key]);
      if (step.wired.has(key) && step.fields.has(key) || sameValue(value, savedValue(step, key))) delete updates[key];
      else touched.add(key);
    }
    return updates;
  }

  function withEdits(step: Step, updates: Config): Step | null {
    if (Object.entries(updates).every(([key, value]) => sameValue(savedValue(step, key), value))) return step;
    const { id, kind, entry, def } = step, { connected } = def, spec = entry.interface, rows = Object.values(spec.groups).flatMap(({ members }) => members), before = { ...spec.values, ...spec.args }, saved = { ...before, ...updates };
    if (def.rows && Object.keys(updates).some(key => Object.hasOwn(def.signature.fields, key))) return null;
    const { config, locals, roles, unused, labels, refused } = resolveInputs(kind, saved, connected, rows);
    const kept = Object.entries(refusedBy(step)).filter(([key]) => !Object.hasOwn(updates, key));
    const next: Entry = { ...entry, signature: undefined, interface: { ...spec, config, locals, roles, unused, values: { ...spec.values, ...updates }, refused: { ...Object.fromEntries(kept), ...refused }, labels: { ...spec.labels, ...labels } } };
    return buildPlan([id], [next], { plan: new Map([[id, step]]) }).get(id) ?? step;
  }

  type DrawingJob = ReturnType<typeof startDrawing>;
  type Complete = DrawingJob & { result: Described; old: boolean };
  const queue = new Map<string, number>(), costs = new Map<string, number>();
  const jobs = new Map<string, DrawingJob>(), completed = new Map<string, Complete>(), hurried = new Map<string, { round: number; layout: boolean }>(), PIECE = 8;
  let paging = false, spent = 0;
  const drew = () => {
    const time = spent;
    spent = 0;
    return time || undefined;
  };
  let viewport: Viewport | undefined, full = false, round = 0, last = { start: 0, room: 0 };

  const densityOf = (view: Viewport, id: string) => (view.density ?? 2) * (view.faces?.[id]?.scale ?? 1);

  const wantedOf = ({ held, popup, faces }: Viewport, id: string) => ({ pulled: id === held, opened: popup?.node === id ? popup.key : null, asked: faces?.[id] });

  const windowsOf = (windows: Windows | undefined, id: string) => ({ monitors: windows?.monitors ?? [], open: windows?.open[id] ?? null });

  function forDisplay(live: Step, root?: Seen): Seen | undefined {
    const sample = seen(live, root), views = pictures.shownIn(live.id);
    return sample && {
      ...sample, memory: memoryOf(live, sample), busy: works(live, sample), counts: countsOf(live, root),
      error: complaintOf(live, sample, views) ?? views.fault ?? undefined,
      waits: !!sample.late,
    };
  }

  function startDrawing(live: Step, view: Viewport) {
    const { state } = graph.live, { id } = live, old = shown.displays.get(id);
    const root = (state.observed ?? state.previews ?? state.samples).get(id);
    const cache = forDisplay(live, root), clock = api.groups.clock(live.entry.owner);
    const { windows } = view, { pulled, opened, asked } = wantedOf(view, id), step = { ...live };
    const frame: Motion = { density: densityOf(view, id), pixels: view.pixels, touch: view.touch, now: clocks.wall(), moving: false, still: !view.motion, tracks: old?.tracks, views: old?.views && [...old.views], lines: old?.lines };
    const draw = () => drawing(step, cache, clock, frame, windows, pulled, opened, asked, (view.peer || 2 ** 40) + ++serial, old?.looks);
    return { live, step, root, revision: live.def.local?.revision, cache, clock, frame, windows, pulled, opened, asked, draw, iterator: draw(), running: false, round, since: pictures.begin(id) };
  }

  function changed(job: DrawingJob) {
    const { state } = graph.live;
    return job.root !== (state.observed ?? state.previews ?? state.samples).get(job.live.id) ||
      job.revision !== job.live.def.local?.revision;
  }

  const isNew = (id: string, job: Complete) => job.round >= (hurried.get(id)?.round ?? 0) || !job.old && !changed(job);

  const keeps = ({ pulled, live }: DrawingJob, { id, def, structure, cabled }: Step) =>
    pulled === (viewport!.held === id) && live.def.local === def.local && live.structure === structure && (!live.media.tells || sameValue(live.cabled, cabled));

  function drawOne(id: string, deadline?: number) {
    const live = graph.live.plan.get(id);
    if (!live || !viewport) return void hurried.delete(id);
    let job = jobs.get(id);
    if (!job || job.running || job.frame.density !== densityOf(viewport, id) || !sameValue(wantedOf(viewport, id), { pulled: job.pulled, opened: job.opened, asked: job.asked }) || !(job.frame.painting && keeps(job, live)) && (job.live !== live || !viewport.rate && changed(job))) {
      if (job?.live === live) live.displayTimeout = job.step.displayTimeout;
      jobs.set(id, job = startDrawing(live, viewport));
    }
    job.frame.deadline = deadline;
    pictures.asked.clear();
    pictures.largest();
    job.running = true;
    pictures.slice(deadline, job.frame);
    const at = clocks.wall(), next = job.iterator.next(), took = clocks.wall() - at;
    probe.ran("display", id, took);
    if (paging || hurried.has(id)) spent += took;
    pictures.slice();
    job.frame.area = Math.max(job.frame.area ?? 0, pictures.largest());
    job.running = false;
    if (!next.done) {
      queue.set(id, clocks.wall());
      return;
    }
    live.displayTimeout = job.step.displayTimeout;
    live.clockTick = job.step.clockTick;
    if (job.frame.late) {
      live.layout = undefined;
      job.frame.late = false;
      if (changed(job) && !keeps(job, live)) jobs.delete(id);
      else {
        job.frame.painting = true;
        job.iterator = job.draw();
      }
      queue.set(id, clocks.wall());
      return;
    }
    jobs.delete(id);
    live.layout = job.live !== live || pictures.failures.has(job.step) ? undefined : job.step.layout;
    completed.set(id, { ...job, live, result: next.value, old: job.live !== live });
    pictures.finish(id, job.since);
    if (job.live !== live || changed(job)) queue.set(id, clocks.wall());
  }

  const areaOf = (id: string) => shown.displays.get(id)?.area ?? 0;
  function drawAll(ids: readonly string[]) {
    const sorted = ids.toSorted((a, b) => areaOf(b) - areaOf(a));
    each(sorted.splice(0, 1), id => drawOne(id));
    if (jobs.size) pictures.send();
    each(sorted, id => drawOne(id));
    if (jobs.size) pictures.flush();
  }

  function startNext(ids: readonly string[]) {
    const next = ids.filter(id => queue.has(id) && !jobs.has(id));
    drawAll(next);
    for (const id of next) completed.delete(id);
  }

  const hurries = (id: string) => hurried.has(id) && !jobs.get(id)?.frame.painting;

  function drawFirst(ids: readonly string[], held?: string) {
    const rank = (id: string) => id === held ? 2 : sight.has(id) ? 1 : 0;
    const time = clocks.wall(), end = time + PIECE;
    let started = false;
    each(ids.toSorted((a, b) => rank(b) - rank(a) || areaOf(b) - areaOf(a)), id => {
      if (id !== held && clocks.wall() + (costs.get(id) ?? 0) >= end && started) {
        if (!queue.has(id)) queue.set(id, time);
        return;
      }
      started = true;
      queue.delete(id);
      drawOne(id, id === held ? undefined : end);
    });
    pictures.flush();
  }

  function spare(start?: number, target = 0) {
    const { state, hz } = graph.live, ticked = start !== undefined;
    if (ticked) last = { start, room: Math.min(1000 / hz, (clocks.position(state.clock, 1) - target) * 1000) };
    if (!viewport?.rate) return;
    const due = last.start + last.room / viewport.rate - .5, waiting = [...queue], ahead = waiting.filter(([id]) => hurries(id));
    if (!ticked && !ahead.length) return;
    ahead.sort(([a], [b]) => Number(sight.has(b)) - Number(sight.has(a)));
    const late = ticked ? Math.max(due, clocks.wall() + PIECE) : due;
    let started = false;
    for (const [id, asked] of [...ahead, ...waiting.filter(([id]) => !hurries(id))]) {
      const hurry = hurries(id), end = hurry ? late : due, began = clocks.wall(), left = end - began;
      if (left < .25) break;
      const estimate = jobs.has(id) ? .25 : (costs.get(id) ?? .5);
      if (estimate > left && (started || !hurry && began - asked < Math.max(150, estimate * 25))) continue;
      started = true;
      queue.delete(id);
      each([id], () => drawOne(id, end));
      const elapsed = clocks.wall() - began;
      costs.set(id, elapsed);
    }
    if (started) pictures.flush();
    if (!ticked && completed.size) pictures.tell();
  }

  function catchUp() {
    const { plan } = graph.live;
    for (const [id, job] of completed) if (job.live !== plan.get(id)) completed.delete(id);
    for (const id of hurried.keys()) {
      const live = plan.get(id);
      if (!live || api.groups.away(live.entry.owner)) hurried.delete(id);
      else if (!queue.has(id) && !jobs.has(id) && !completed.has(id)) queue.set(id, clocks.wall());
    }
  }

  function isStale(id: string, view: Viewport) {
    const { plan, state } = graph.live, old = shown.displays.get(id), live = plan.get(id);
    if (jobs.has(id) || !old || !live || pictures.failures.has(old.step) || old.moving || old.until !== undefined || old.timeout || old.toolkit !== toolkit) return true;
    const layout = old.step.layout;
    if (old.live !== live && (!layout || layout !== live.layout) || old.revision !== live.def.local?.revision) return true;
    if (layout?.facts.density !== undefined && (layout.facts.density !== densityOf(view, id) || layout.facts.pixels !== view.pixels)) return true;
    if (layout?.facts.pulled !== undefined && old.pulled !== (view.held === id) || old.opened !== (view.popup?.node === id ? view.popup.key : null) ||
      !sameValue(old.asked, view.faces?.[id]) || layout?.facts.windows && !sameValue(windowsOf(view.windows, id), layout.facts.windows)) return true;
    const root = (state.observed ?? state.previews ?? state.samples).get(id), last = old.cache;
    if (pictures.rows.has(id)) return true;
    if (old.root === root && !root?.files && !last?.busy && !works(live, root)) return false;
    const cache = forDisplay(live, root);
    return cache?.busy !== last?.busy || cache?.error !== last?.error || cache?.waits !== last?.waits || cache?.answered !== last?.answered ||
      !sameValue(cache?.place, last?.place) || !sameValue(cache?.diagram, last?.diagram) || !sameValue(cache?.memory, last?.memory) ||
      !sameValue(cache?.inputs, last?.inputs) || !sameValue(cache?.value, last?.value) || !sameValue(cache?.counts, last?.counts);
  }

  function drawLive(now: readonly string[], view: Viewport, fresh: boolean, whole: boolean, layout: boolean, delivered: string[], previous: ReadonlySet<string>) {
    pictures.heard();
    let pieces = false;
    fresh ||= !viewport || full !== whole || view.peer !== viewport.peer;
    if (fresh) {
      queue.clear();
      jobs.clear();
      completed.clear();
    }
    full = whole;
    viewport = view;
    if (!fresh) now = now.filter(id => isStale(id, view));
    if (previous !== sight) for (const [id, work] of hurried) if (!work.layout && !sight.has(id)) hurried.delete(id);
    if (layout || view.rate && previous !== sight) {
      round++;
      for (const id of now) if (layout || !previous.has(id) && !hurried.has(id)) hurried.set(id, { round, layout });
    }
    if (view.rate) {
      if (!layout) {
        for (const entries of [queue, jobs, completed]) for (const id of entries.keys()) if (!sight.has(id) && !hurried.has(id)) entries.delete(id);
        const time = clocks.wall();
        for (const id of now) if (!queue.has(id)) queue.set(id, time);
      } else drawFirst(now, view.held);
    } else if (hurried.size && !layout && !whole) {
      drawFirst([...new Set([...now, ...hurried.keys(), ...queue.keys(), ...jobs.keys()])], view.held);
      pieces = true;
    } else {
      if (hurried.size) now = [...new Set([...now, ...hurried.keys()])];
      for (const id of jobs.keys()) if (!now.includes(id)) jobs.delete(id);
      completed.clear();
      queue.clear();
      drawAll(now);
    }
    catchUp();
    const result = paintSnapshot(view, fresh, whole, delivered);
    completed.clear();
    if (!view.rate && !pieces) startNext(now);
    return result;
  }

  function paintSnapshot({ peer = 0 }: Viewport, fresh: boolean, whole: boolean, delivered?: string[]) {
    if (fresh) {
      for (const key of ["displays", "parts", "counts"] as const) shown[key].clear();
      shown.dropped = [];
    }
    const visible = [...completed.keys()];
    for (const [id, job] of completed) {
      if (isNew(id, job)) hurried.delete(id);
      else if (!jobs.has(id)) queue.set(id, clocks.wall());
    }
    const staged = new Map<unknown, { readonly number: number; readonly used: readonly number[] }>(), painted: (readonly [id: string, face: Shown])[] = [];
    const again: string[] = [];
    let animate = false, transitioning = false, settling = false, waits = false;
    const first = peer + shown.serial, lives = (number?: number) => number !== undefined && (number > first && number <= peer + shown.serial || shown.counts.has(number)), number = (content: unknown, used: readonly number[] = []) => {
      const known = shown.parts.get(content) ?? staged.get(content)?.number;
      if (known !== undefined) return known;
      const own = peer + ++shown.serial;
      staged.set(content, { number: own, used });
      return own;
    };
    each(visible, id => {
      const finished = completed.get(id)!;
      const { step, cache, frame, windows, pulled, opened, asked, result: display } = finished;
      const old = shown.displays.get(id), unread = !!step.displayTimeout?.tries;
      const start = probe.on ? probe.now() : 0;
      waits ||= unread || !!frame.late;
      if (unread || frame.late) {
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
      const sheet: Sheet = { lives, number, used: [] }, text = (editorUi || peer) && !whole ? writeDisplay(display, old?.looks, sheet, step.layout) : JSON.stringify(display);
      painted.push([id, {
        live: finished.live, root: finished.root, revision: finished.revision,
        step, cache, toolkit, windows, pulled, opened, asked, timeout: step.displayTimeout, text, used: sheet.used, looks: { card: display.card, surface: display.popup?.surface, lines: display.lines },
        tracks: frame.tracks, views: frame.views, lines: frame.lines, until: frame.until, area: frame.area || old?.area, touch: frame.touch,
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
    const usedBy: Record<string, number[]> = Object.create(null);
    const changed: string[] = [], replaced: number[] = [], hands: (readonly [string, number, number])[] = [], recovered: string[] = [];
    for (const [id, next] of painted) {
      const old = shown.displays.get(id);
      shown.displays.set(id, next);
      if (old?.timeout && !next.timeout) recovered.push(id);
      if (old?.text === next.text) continue;
      delivered?.push(id);
      const layout = next.step.layout;
      if (layout?.hands.size) {
        const { frame: { now, still }, clock } = completed.get(id)!;
        hands.push([id, layout.serial, now]);
        latest = Math.max(latest, layout.serial);
        const { windows, pulled, opened, asked } = next;
        offered.set(layout.serial, { step: next.step, sample: next.cache, clock, memory: next.cache?.memory ?? nothingHeld, hands: layout.hands, screen: { now, still, windows, pulled, opened, asked } });
      }
      const { used } = next, was = old?.used ?? [];
      if (peer) {
        const parts = new Set(used);
        for (const part of parts) for (const child of shown.counts.get(part)?.used ?? []) parts.add(child);
        usedBy[id] = [...parts];
      }
      used.forEach((number, i) => { if (number !== was[i]) count(number); });
      was.forEach((number, i) => { if (number !== used[i]) replaced.push(number); });
      changed.push(JSON.stringify(id) + ":" + next.text);
    }
    release(replaced);
    const parts: string[] = [], prints: number[] = [], contents: Uint8Array[] = [];
    for (const [content, { number }] of staged) {
      if (!(content instanceof Print)) parts.push("[" + number + "," + content + "]");
      else {
        prints.push(number);
        contents.push(content.bytes);
      }
    }
    const { dropped, hidden } = shown;
    shown.dropped = [];
    shown.hidden = [];
    const json = '{"used":' + JSON.stringify(usedBy) + ',"again":' + JSON.stringify(again) + ',"hands":' + JSON.stringify(hands) + ',"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":' + JSON.stringify(prints) + ',"dropped":' + JSON.stringify(dropped) + ',"hidden":' + JSON.stringify(hidden) + ',"missing":' + JSON.stringify([...new Set(pictures.missing.splice(0))]) + ',"waits":' + waits +
      ',"recovered":' + JSON.stringify(recovered) + ',"animate":' + animate + ',"transitioning":' + transitioning + ',"settling":' + settling + ',"awake":' + visible.some(id => graph.live.plan.get(id)?.clockTick !== undefined) + "}";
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

  function describe(...args: Parameters<typeof drawing>): Described {
    const job = drawing(...args);
    for (;;) {
      const next = job.next();
      if (next.done) return next.value;
    }
  }

  function* drawing(node: Step | undefined, cache?: Seen, clock = graph.live.state.clock, frame?: Motion, windows?: Windows, pulled = false, opened: string | null = null, asked?: FaceRequest, ticket?: number, before?: Looks): Generator<void, Described> {
    const step = node ?? fail("display", "unknown node"), { config, shapes, outputs, bindings } = step;
    if (step.entry.portError !== undefined) return {};
    if (step.def.error !== undefined) return { error: step.def.error };
    const { local, outlets } = step.def, revision = local?.revision;
    const busy = cache?.busy ?? works(step, cache);
    const facts: Results & Pick<Seen, "error" | "busy"> & { readonly keys: string[] } = {
      get keys() { return Object.keys(cache?.memory ?? {}); },
      density: frame?.density ?? 2, pixels: frame?.pixels, lengths: local?.lengths,
      busy, answered: cache?.answered, error: reason(cache?.error ?? faultOf(step.id)), waits: cache?.waits ?? !!cache?.late, diagram: cache?.diagram,
      windows: windowsOf(windows, step.id), pulled, opened,
    };
    const popup: Described["popup"] = opened === null ? undefined : { name: opened };
    const input = (name: string) => cache?.inputs?.[name];
    const result = (name: string) => cache?.value?.[name];
    const recall = (name: string) => api.atKey(cache?.memory, name);
    const described = (layout: Drawing): Described => {
      const driven: Record<string, unknown> = Object.create(null);
      for (const key of step.fields) {
        if (step.wired.has(key) && Object.hasOwn(config, key)) {
          const current = input(key);
          driven[key] = typeof current === "object" ? null : current;
        }
      }
      const counts = cache?.counts;
      if (popup) popup.surface = layout.surface;
      const { card, lines } = layout;
      const code_error = cache?.error && (cache.place || step.entry.interface.wgsl)
        ? { message: cache.error, place: cache.place } : undefined;
      return { card, popup, lines, driven, code_error, limits: layout.limits, counts, media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    };
    const { displayTimeout } = step;
    if (displayTimeout) {
      displayTimeout.cache ??= cache;
      const before = displayTimeout.cache;
      displayTimeout.waiting = displayTimeout.resume || !!displayTimeout.tries || before !== cache &&
        !sameValue(before?.inputs, cache?.inputs);
      if (!displayTimeout.waiting || clocks.wall() < displayTimeout.until) {
        step.clockTick = undefined;
        return { popup, error: displayTimeout.error, busy: busy || undefined };
      }
      retry(step, "displayTimeout");
    }
    motionFrame = frame;
    let faults = mediaErrors = step.layout?.mediaErrors ?? new Set<string>();
    let { clockTick } = step;
    const resume = () => { enter(step, undefined, { clock, display: true, cache });
    clocks.enter(clock); };
    resume();
    try {
      const last = step.layout;
      const reset = !last || last.revision !== revision || last.moving || !sameValue(last.asked, asked) || (clockTick !== undefined && clockTick !== clock.tick) ||
        Object.entries(last.facts).some(([key, value]) => !sameValue(facts[key], value));
      if (!reset && frame && last.refresh && last.card.face && clockTick === undefined &&
          last.reads.every(([key]) => Number.isFinite(input(key))) && last.results.every(([key]) => Number.isFinite(result(key)))) {
        const changes: { values?: string[] } = { values: [] };
        const face = last.refresh(last.card.face, (key, output) => (output ? result(key) : input(key)) as number, changes);
        const update = face === last.card.face ? last.update : changes.values && { base: last.update?.base ?? last.card.face, values: changes.values };
        step.layout = {
          ...last, card: { ...last.card, face }, update, until: frame.until,
          reads: last.reads.map(([key]) => [key, input(key)]), results: last.results.map(([key]) => [key, result(key)]),
        };
      } else if (!step.layout || step.layout.refresh || reset || step.layout.until !== undefined && frame && step.layout.until <= frame.now ||
          step.layout.reads.some(([key, value]) => !sameValue(cache?.inputs?.[key], value)) ||
          step.layout.results.some(([key, value]) => !sameValue(result(key), value)) ||
          step.layout.recalls.some(([key, value]) => !sameValue(recall(key), value))) {
        const reads = new Map<string, unknown>(), results = new Map<string, unknown>(), recalls = new Map<string, unknown>();
        const met = new Map<unknown, readonly [key: string, output: boolean]>(), noted = <T>(value: T, key: string, output: boolean) => {
          if (value !== null && typeof value === "object") met.set(value, [key, output]);
          return value;
        };
        let controls = true;
        const extra: Record<string, Kind> = Object.create(null);
        const outputKind = (key: string) => outputs[key] ?? extra[key];
        const one = (key: string, control = false) => {
          controls &&= control;
          const value = result(key);
          results.set(key, value);
          return noted(hand(outputKind(key), value), key, true);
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
        const outputNames = Object.keys(outputs), drawn = outlets && Object.create(null) as Record<string, number>;
        const hidden = [new Map<string, boolean>(), new Map<string, boolean>()], ends = new Map<string, object | null>();
        const sizeOutputs = outlets && drawn && ((ends?: Map<string, object | null>) => {
          step.media.tells = true;
          told.lengths = facts.lengths;
          for (const [key, { min = 0, shape, members }] of Object.entries(outlets)) {
            let count = 0;
            if (ends) {
              const member = api.memberOf("output:" + key);
              for (const [name, spot] of ends) if (spot === null && member(name)) count = Math.max(count, Number(name.slice(7 + key.length)) + 1);
            }
            count = drawn[key] = Math.max(min, count || local?.lengths?.[key] || 0);
            if (count > 1000) fail(key, "too many sockets");
            for (let i = members.length; i < count; i++) {
              const name = key + i;
              if (!Object.hasOwn(extra, name)) outputNames.push(name);
              extra[name] = shape;
            }
            if (ends) for (let i = count; i < Math.max(members.length, local?.lengths?.[key] ?? 0); i++) {
              const name = key + i;
              hidden[1].set(name, step.cabled.includes(name));
            }
          }
        });
        sizeOutputs?.();
        const ports = rowSlots(step), real = ports.key;
        const context = Object.freeze({
          config: ports.present(config),
          get busy() { return told.busy = facts.busy; },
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
              surface = snapshot(ports.store(build()), "display", false, was?.surface);
              Object.assign(cardNow, { at, count });
            }
            return toolkit.press("open", { name });
          },
        });
        cardError = () => context.busy ? null : context.error as string | null;
        cardWaits = () => (told.waits = facts.waits) ? pictures.card.trouble("late").message : null;
        const { names: bundles } = step.def, grouped = new Set(Object.values(bundles).flat()), inputNames = [...Object.keys(bundles), ...bindings.map(([name]) => name).filter(name => !grouped.has(name))];
        const taken = (name: string, read: (name: string) => unknown) => {
          if (!Object.hasOwn(bundles, name)) return Object.hasOwn(shapes, name) ? read(name) : undefined;
          const members = bundles[name];
          return Object.freeze(members.map(read));
        };
        const arrived = (name: string) => {
          const value = readInput(name);
          if (!cache?.inputs || local?.changed?.has(name) && !step.wired.has(name)) return step.fixed[name];
          return value;
        };
        const held = (name: string) => {
          const value = recall(name);
          recalls.set(name, value);
          return lists.open(value);
        };
        const heldNames = () => {
          return told.keys = facts.keys;
        };
        const view = (names: () => readonly string[], read: (name: string) => unknown): Results => new Proxy({}, {
          get: (_, name) => typeof name === "string" ? read(name) : undefined,
          has: (_, name) => typeof name === "string" && names().includes(name),
          ownKeys: () => [...new Set(names())],
          getOwnPropertyDescriptor: (_, name) => typeof name === "string" && names().includes(name) ? { configurable: true, enumerable: true, value: read(name) } : undefined,
        });
        const known = new Set(inputNames);
        const answer = () => {
          told.answered = facts.answered;
          if (!cache?.answered) return;
          const result = Object.create(null);
          const grouped = new Set<string>();
          for (const [key, { members }] of Object.entries(outlets ?? {})) {
            const length = local?.lengths?.[key] ?? members.length;
            for (let i = 0; i < Math.max(length, members.length); i++) grouped.add(members[i] ?? key + i);
            Object.defineProperty(result, key, { enumerable: true, get: () => Object.freeze(Array.from({ length }, (_, i) => one(members[i] ?? key + i))) });
          }
          for (const key of outputNames) if (!grouped.has(key))
            Object.defineProperty(result, key, { enumerable: true, get: () => one(key) });
          return Object.freeze(result);
        };
        let places = 0;
        const stamp = ticket ?? ++serial, hands = new Map<string, Gesture>(), wired = (key: string) => step.wired.has(key);
        const stray = (step.entry.interface.stray ?? []).filter(port => !Object.hasOwn(step.groups, port));
        const { unused = [], vacant = [] } = step.entry.interface;
        const covered = unused.filter(key => Object.hasOwn(shapes, key) && !vacant.includes(key) && !stray.includes(key));
        const gone = asked?.gone?.filter(name => !Object.hasOwn(outputs, name)) ?? [];
        const canvases: Generator<void, void>[] = [], waiting: ((limit?: number) => boolean)[] = [];
        let limit: number | undefined;
        const current = cardNow = {
          slots: step.entry.interface.slots,
          hidden, sizeOutputs: sizeOutputs && (() => sizeOutputs(ends)),
          connected(key: string, input: boolean) {
            if (input) return wired(real(key));
            step.media.tells = true;
            return step.cabled.includes(key);
          },
          get density() { told.pixels = facts.pixels; return told.density = facts.density; },
          prepare(paint: (limit?: number) => boolean) {
            if (frame?.pixels && !limit) {
              waiting.push(paint);
              return true;
            }
            try { return paint(limit); }
            catch (error) {
              if (!frame || troubleOf(error).passing !== "late") throw error;
              waiting.push(paint);
              return true;
            }
          },
          canvases: canvases as Generator<void, void>[] | undefined, reported: view(heldNames, held),
          at: "", count: 0, serial: stamp, hands, wired: (name: string) => wired(real(name)), guest: asked?.guest,
          stray: covered.length ? [...stray, ...covered] : stray, gone, refused: ports.present(refusedBy(step)), held: (name: string) => Object.hasOwn(config, real(name)), context,
          value(name: string, output: boolean, control?: boolean) {
            if (output) return one(name, control);
            const key = real(name);
            return wired(key) ? readInput(key, control) : fieldValue(step, key, config);
          },
          kind: (name: string, output: boolean) => output ? extra[name] ?? saidKind(step, name, true) : saidKind(step, real(name), false),
          label: (name: string, output: boolean) => (output ? step.entry.interface.labels.outputs?.[name] : step.labels[real(name)]) ?? sentence(name),
          group(name: string) {
            const group = step.groups[name];
            return ports.shifted ? { ...group, members: group.members.map(ports.slot) } : group;
          },
          known: (name: string) => Object.hasOwn(step.slots, real(name)) || Object.hasOwn(step.groups, name),
          inputs: Object.fromEntries(Object.keys(shapes).map(key => [ports.slot(key), step.roles[key] ?? "required"])), vacant, groups: Object.keys(step.groups), outputs: outputNames,
          args: Object.keys(step.args), defaults: Object.keys(step.args).filter(key => !Object.hasOwn(step.entry.interface.args ?? {}, key) && !Object.hasOwn(local?.initial ?? {}, key)),
          shown: new Set<string>(), ends, kindOf: (value: unknown) => met.has(value) ? saidKind(step, ...met.get(value)!) : undefined,
          place: () => ({ at: places, room: asked?.places?.[places++] }),
          still(data: Body) {
            const made = snapshot(data, "display", true);
            settled.add(made);
            return made;
          },
        };
        const given = Object.create(null);
        for (const name of known) Object.defineProperty(given, name, { enumerable: true, get: () => taken(name, arrived) });
        step.drawChild = toolkit.slotBox;
        const face = local?.display ? local.display(Object.freeze(given), answer()) : toolkit.standard();
        function* pause() {
          const read = clocks.leave(), error: typeof cardError = cardError, waits: typeof cardWaits = cardWaits;
          leave(null);
          motionFrame = cardNow = mediaErrors = cardError = cardWaits = undefined;
          yield;
          resume();
          clocks.asked[0] = read;
          motionFrame = frame;
          cardNow = current;
          mediaErrors = faults;
          cardError = error;
          cardWaits = waits;
        }
        for (const canvas of canvases) {
          while (!canvas.next().done) {
            if (frame?.deadline !== undefined && clocks.wall() >= frame.deadline) yield* pause();
          }
        }
        current.canvases = undefined;
        const made = toolkit.whole(face) ?? fail("display", "expected a box");
        const { wish } = cardNow as { readonly wish?: { readonly port: string; make(): Card } };
        const rows = editorUi && (step.doors.length || wish) ? apart(frame, () => step.doors.flatMap(port => {
          const output = port.startsWith(">"), key = output ? port.slice(1) || outputNames[0] : port;
          if (!Object.hasOwn(output ? outputs : shapes, key)) return [];
          const line = output ? toolkit.showing(key, one(key)) : toolkit.lineIn(made, ports.slot(key));
          if (!line) return [];
          const { plain, ...surface } = line;
          return [{ port: plain ? "=" + key : output ? ">" + key : port, surface }];
        }).concat(wish ? [{ port: wish.port, surface: wish.make() }] : [])) : undefined;
        if (frame?.pixels && waiting.length) {
          limit = Math.max(1, Math.floor(frame.pixels / waiting.length));
          for (const paint of waiting.splice(0)) current.prepare(paint);
        }
        while (waiting.length) {
          if (frame) frame.painting = true;
          yield* pause();
          for (const paint of waiting.splice(0)) current.prepare(paint);
        }
        const marked = (wired: boolean) => hidden.map((side, i) => [...side].filter(([, connected]) => wired === connected).map(([name]) => i ? name : real(name)));
        const absent = hidden.some(side => side.size) && { hidden: marked(false), dimmed: marked(true) };
        const shown = absent || drawn ? { ...made, ports: { ...absent, ...drawn && { outlets: drawn } } } : made;
        const card = snapshot(ports.store(shown), "display", false, was?.card);
        const sets = (): Readonly<Record<Side, Set<string>>> => ({ input: new Set(), output: new Set() }), anchors = sets(), seats = sets();
        const sides: Readonly<Record<Side, object>> = { input: { ...shapes, ...step.groups }, output: outlets ? { ...outputs, ...extra } : outputs };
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
          if ("label" in location && typeof location.label !== "string") fail("ports", "expected a label");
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
          if (value != null) return type === "number" ? Number.isFinite(value) : typeof value === type;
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
              if (type === "channel" && value != null && typeof value !== "string") fail("surface", "expected a channel");
              if (["file", "folder", "target", "device", "learn", "window"].includes(type) && !accepts(binding, "string"))
                fail("surface","expected a text field");
              const drag = type === "slide" || type === "scrub";
              if (drag && !accepts(binding, "number"))
                fail("surface","expected a number field");
              if (!!element.drag !== drag)
                fail("surface","action does not match gesture");
            }
          }
          if (element.edit) {
            const { binding, action } = element.edit;
            if (element.press || element.drag && (element.drag.type !== "slide" || element.drag.binding !== binding)) fail("surface", "choose a press, a drag, or typing");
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
        const lines = rows?.map(({ port, surface }, i) => {
          const copy = snapshot(ports.store(surface), "display", false, was?.lines?.[i]?.surface);
          openEdits(copy.root);
          return { port, surface: copy };
        });
        if (surface) collectElement(surface.root);
        const limits: Record<string, object> | undefined = asked?.guest ? Object.create(null) : undefined;
        if (limits) for (const key of Object.keys(config)) {
          const slot = step.slots[key];
          if (!slot) continue;
          const kind = slot.kind.optional ?? slot.kind, { min, max, unit, step: increment } = kind.type === "array" && kind.items ? kind.items : kind;
          const color = api.colored(kind);
          const compound = color && outputs[key] && api.colored(outputs[key]);
          const saved = savedValue(step, key);
          const plain = typeof saved === "number" || typeof saved === "boolean" || typeof saved === "string";
          const value = compound ? one(key) : plain && !wired(key) ? saved : undefined;
          const channels = compound ? Object.keys(shapes) : undefined;
          const current = Array.isArray(value) && gap(value, config[key]) < 1e-12 ? config[key] : value;
          limits[key] = { type: kind.type, length: kind.length, optional: !!slot.kind.optional || startsEmpty(step, key) || undefined, min, max, unit, step: increment, color: color || undefined, current, channels, driven: channels?.some(wired) || undefined };
        }
        const refresh = controls && !ports.shifted && !lines && !hands.size && !surface && !recalls.size && !frame?.moving && frame?.until === undefined
          ? cardNow.refresh : undefined;
        step.layout = { serial: stamp, revision, limits, hands, card, surface, asked, lines, refresh, mediaErrors: faults, facts: told, moving: frame?.moving, until: frame?.until, reads: [...reads], results: [...results], recalls: [...recalls] };
        if (step.past?.displayTimeout) step.past.displayTimeout.over = true;
      } else if (frame) frame.until = step.layout.until;
      return described(step.layout);
    } catch (error) {
      const late = troubleOf(error).passing === "late";
      if (frame) frame.late = late;
      if (!late) step.media.lastError = trace(error);
      return { popup, error: late ? undefined : step.media.lastError,
        media_error: [...faults].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = cardNow = mediaErrors = cardError = cardWaits = undefined;
      step.drawChild = undefined;
      step.clockTick = clocks.leave() ? clock.tick : clockTick;
      leave(null);
    }
  }

  return {
    reported: () => cardNow?.reported ?? {}, spare, grabbedStarts, letGo, locate, portCap, installUi, mediaError, nodeError, nodeWaits, inEditor: () => editorUi, previewSnapshot, landed, page, drew, forgetRows, uiAction, aim, withEdits, describe,
  };
};
