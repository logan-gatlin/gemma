import type { Kind, Sound, Table, Trace } from "../libraries/core/index.ts";
import type { Clock, Config, Def, Draft, Entry, Fail, Fault, Frame, Instance, Kinds, Media, Memory, Passing, Plan, Results, Sample, Shared, Source, Step, Timeout, Values, Wire } from "./types.ts";

interface Contexts { new (inputs: Results, clock: Clock | null, previous: Memory | null, draft: Draft): object }
interface Runner { readonly def: Instance; readonly Context: Contexts; readonly stands?: Step["stands"] }
type Proofs = readonly (ReadonlySet<object> | undefined)[];
interface Ticking { readonly edited?: boolean; readonly ticking?: boolean; readonly force?: boolean; readonly full?: boolean }

export default (api: Shared & Values & Kinds & Media) => {
  "use strict";
  const {
    core: { any, array }, weaver, programs, office, lists, watch, probe, clocks, sharing, graphics, Retold, seconds, troubleOf, tookTooLong, resolve, disk, denied = {}, make, graph, outside, wait, definitions, declared, barred,
    sameValues, copy, resource, trace, strictly, emptyOutputs, mapRecord, snapshot, common, valued, limited, reading, rowsOf, empties, tabled, hand,
    longPorts, checkedOutputs, admit, sizeOf, kept, pictures, sameValue, memberOf, bundler, recording = () => null,
  } = api, fail: Fail = api.fail;
  const { freezeTree } = lists;
  let now = 0;
  function enter(step: Step, raw: readonly unknown[] | undefined, { clock, data, display = false, cache, draft, look }: Partial<Pick<Frame, "clock" | "data" | "display" | "cache" | "draft" | "look">>) {
    const frame: Frame = { step, id: step.id, raw, clock, data, display, shut: display, cache, draft, look, start: now || clocks.wall(), inner: 0, rested: watch.node?.rested ?? watch.rested };
    watch.node = frame;
    now = 0;
    watch.beat(2 * (step.index ?? 0) + (display ? 2 : 1));
    return frame;
  }

  function leave(outer: Frame | null) {
    if (outer && watch.node) outer.inner += clocks.wall() - watch.node.start;
    watch.node = outer;
    if (!outer) watch.beat(0);
  }

  watch.again = () => {
    clocks.leave();
    watch.node = null;
    lists.settle();
  };

  function each<T>(items: readonly T[], visit: (item: T) => void) {
    const { budget } = watch, slice = budget / 8;
    let i = 0;
    if (!watch.limited) {
      for (; i < items.length; i++) visit(items[i]);
      return false;
    }
    const batch = () => {
      const start = now = clocks.wall();
      do {
        visit(items[i]);
        now = clocks.wall();
      } while (++i < items.length && now - start < slice);
    };
    let seen = new Set<unknown>(), last = -1;
    while (i < items.length) {
      try {
        watch.limit(batch, Math.ceil(budget + slice));
        now = 0;
      } catch (error) {
        now = 0;
        if (!tookTooLong(error)) throw error;
        if (i !== last) [seen, last] = [new Set(), i];
        overtime(error, seen);
      }
    }
    return last >= 0;
  }

  function overtime(error: unknown, seen: Set<unknown>) {
    const frame = watch.node, timed = clocks.leave();
    watch.node = null;
    lists.settle();
    const data = frame?.data, progress = data ?? watch.finished;
    const guilty = frame && clocks.wall() - frame.start - frame.inner - watch.starved >= 0.9 * watch.budget;
    if (!guilty && !seen.has(progress)) {
      seen.add(progress);
      if (data) try { each([data], data => data.read()); } catch {}
      return;
    }
    const step = frame && graph.live.plan.get(frame.id);
    if (!step) throw error;
    if (frame.look) return keepLook(step, frame, stopped(step, "preview"));
    const timeout = disable(step, { ...frame, timed });
    data?.expire(timeout.error);
  }

  function stopped({ def: { title } }: Step, part?: string | false, stuck = false) {
    const whose = part ? title ? `The ${part} of ${title}` : `This ${part}` : title ?? "This node";
    const what = stuck ? "never finished, so Gemma had to restart its engine" : `took longer than ${seconds(watch.budget)} and was stopped`;
    return `${whose} ${what}. It ${part ? "is drawn" : "runs"} again when an input or a setting changes.`;
  }

  function disable(step: Step, { display, raw, timed, cache }: Partial<Pick<Frame, "display" | "raw" | "cache">> & Pick<Timeout, "timed">, stuck = false) {
    const key = display ? "displayTimeout" : "timeout", past = step.past?.[key], now = clocks.wall();
    const wait = stuck ? Infinity : past && now < past.until + past.wait ? 2 * past.wait : 5 * watch.budget;
    return step[key] = { error: stopped(step, display && "face", stuck), raw, timed, cache, wait, until: now + wait, moving: false, waiting: false };
  }

  function retry(step: Step, key: "timeout" | "displayTimeout") {
    (step.past ??= {})[key] = step[key];
    step[key] = undefined;
  }

  function mustWait(step: Step, raw: readonly unknown[], old: Sample | undefined, { edited, ticking }: Ticking) {
    const { timeout } = step;
    if (!timeout) return false;
    timeout.raw ??= raw;
    const same = sameValues(raw, timeout.raw), clock = timeout.timed || step.def.everyTick;
    if (!same && old?.raw && !sameValues(raw, old.raw)) {
      if (edited && !(ticking && timeout.moving)) return false;
      if (!edited) timeout.moving = true;
    }
    timeout.waiting = (!same || clock) && timeout.wait < Infinity;
    return !timeout.waiting || clocks.wall() < timeout.until;
  }

  function keepLook(step: Step, { start, look, draft }: Pick<Frame, "start" | "look" | "draft">, fault: string | null = null) {
    const at = clocks.wall(), took = at - start, cost = Math.min(took, step.media.look?.took ?? 0);
    const passing = draft?.passing;
    step.media.look = { basis: [], made: null, ...look, fault, at, took, cost, drawn: draft?.drawn, late: !!passing, waits: !!passing?.trouble };
  }

  function note(act: () => void) {
    const notes = watch.node?.draft?.notes;
    if (notes) notes.push(act);
    else act();
  }

  const stuckAt = (step?: Pick<Step, "def" | "kind">, message = "") => ({ message: `${step?.def.title ?? step?.kind}: ${message}`, passing: "late" }) satisfies Fault;

  function carry(acts: readonly (() => void)[]) {
    let trouble: { readonly error: unknown } | null = null;
    for (const act of acts) try {
      act();
    } catch (error) {
      trouble ??= { error };
    }
    return trouble;
  }

  function need(act: () => void) {
    if (graph.compiled) act();
    else note(act);
  }

  const LIVE = "Live input cannot be saved. Connect a ";
  const warned: (readonly [id: string | undefined, words: string])[] = [];
  const devices = { exporting: false, listens: false };
  function useDevice() {
    if (devices.exporting) throw LIVE + "recording instead";
    note(() => { devices.listens = true; });
  }

  const sound = make.sound({ fail, freezeTree, resolve, wall: clocks.wall, useDevice, note, need });
  const { makeReaders, channel } = make.helper({ sharing, office, need, wall: clocks.wall, texture(width, height, data) {
    pictures.grow(data.byteLength);
    return resource({ texture: { format: "r8", width, height } }, data);
  } });
  const reels = { fail, freezeTree, graphics, resolve, useDevice, note, need, wall: clocks.wall, place: sound.place, makeReaders };
  const viewer = {
    name: "live", program: programs.live,
    missing: "PipeWire was not found on this computer",
    alone: "Gemma's program for cameras and screens, gemma-live, is missing",
  };
  const film = make.film({ ...reels, program: programs.film }), eyes = make.live({ ...reels, viewer });
  const savers = make.saver({ ...reels, channel, passes: clocks.note, trace: error => trace(error), copy, isSound: sound.isSound, record: (value, key, hear) => sound.record(value, watch.moment?.tick ?? 0, key, hear), program: programs.save });

  function ticksFor(seconds: number, hz: number) {
    const ticks = Math.min(Math.max(0, seconds) * hz, 2 ** 52), nearest = Math.round(ticks);
    return ticks > nearest * (1 + 1e-12) ? nearest + 1 : nearest;
  }

  const RAW = Symbol("inputs"), PAST = Symbol("previous"), DRAFT = Symbol("draft");
  interface Able { readonly [RAW]: Results; readonly [PAST]: Memory | null; readonly [DRAFT]: Draft; readonly names: Table<readonly string[]>; readonly tick: number; readonly simulationHz: number }
  const unseen = () => {};
  const namesOf = (groups: Table<{ readonly members: readonly string[] }>): Table<readonly string[]> => freezeTree(Object.fromEntries(Object.entries(groups).map(([key, { members }]) => [key, [...members]])));
  const under = (values: Results, key: string, names: Table<readonly string[]>) => Object.hasOwn(names, key) ? Object.entries(values).filter(([name]) => memberOf(key)(name)) : values[key];
  const abilities = {
    every: {
      get [RAW]() { return this[DRAFT].inputs; },
      get [PAST]() { return this[DRAFT].last; },
      get forward() {
        return (input: string) => {
          if (!Object.hasOwn(this[RAW], input)) fail("forward", "unknown input " + input);
          return this[RAW][input];
        };
      },
      get column() { return (input: string, field: string, type?: string) => lists.lend(lists.columnOf(this[RAW][input], field, type)); },
      get listen() {
        return (value: Sound | null) => {
          const { clock } = this[DRAFT];
          if (!clock) fail("listen", "only execute can listen to a sound, and not in the background");
          if (value === null) return null;
          clocks.note();
          return sound.listen(value, clock.tick);
        };
      },
      get realTime() {
        return () => {
          const { clock } = this[DRAFT];
          clocks.note();
          return !clock ? clocks.date() : clock.date ??= clock.began == null ? clocks.date() : clock.began + clock.tick * 1000 / clock.simulationHz;
        };
      },
      get openSound() { return sound.open; },
      get openFilm() { return film.open; },
      get openLive() { return eyes.open; },
      get exporting() { return !!(graph.compiled || this[DRAFT].film); },
      get report() {
        return (value: unknown) => {
          const draft = this[DRAFT];
          draft.told = snapshot(value, "report", true);
          draft.report?.(draft.told);
        };
      },
    },
    speaker: {
      get play() { return (sound: unknown, device: string | null = null) => { (this[DRAFT].played ??= []).push({ sound, device }); }; },
    },
    drives: {
      get drive() {
        return (control: string, value: unknown) => {
          if (typeof control !== "string") fail("drive", "expected the name of a control");
          (this[DRAFT].driven ??= []).push([control, freezeTree(snapshot(value, "drive"))]);
        };
      },
    },
    saves: {
      get saver() { return this[DRAFT].saver; },
    },
    ahead: {
      get recorded() { return recording(watch.node?.id); },
      get record() { return (make: () => unknown) => { this[DRAFT].recorded = make; }; },
    },
    answers: {
      get arrived() { return this[DRAFT].came ?? null; },
    },
    background: {
      get signal() {
        outside().heed();
        return this[DRAFT].signal;
      },
      get again() { return !!this[DRAFT].again; },
      get watchFile() {
        return (path: string) => {
          if (typeof path !== "string" || !path.trim()) fail("watchFile", "expected the path of a file or a folder");
          const files = this[DRAFT].files ??= new Map(), file = resolve(path.trim());
          if (!files.has(file)) files.set(file, disk.stamp(file));
          return file;
        };
      },
      get againIn() {
        return (seconds: number) => {
          if (!(seconds >= 0)) fail("againIn", "expected a number of seconds");
          const draft = this[DRAFT], { film } = draft;
          draft.due = Math.min(draft.due ?? Infinity, film ? film.tick + Math.max(1, ticksFor(seconds, film.hz)) : clocks.now() + 1000 * seconds);
        };
      },
      get warn() {
        return (text: string) => {
          if (typeof text !== "string" || !text.trim()) fail("warn", "expected a text");
          if (graph.compiled || this[DRAFT].film) warned.push([watch.node?.id, text]);
        };
      },
    },
    remembers: {
      get changed() { return (key: string) => this[PAST] !== null && !sameValue(under(this[PAST].inputs, key, this.names), under(this[RAW], key, this.names)); },
      get rises() { return (key: string) => this[PAST]?.inputs[key] === false && this[RAW][key] === true; },
      get saveState() {
        return (value: unknown) => {
          const draft = this[DRAFT];
          draft.state = draft.mould?.copy(value) || snapshot(value, "saveState", true);
        };
      },
    },
    everyTick: {
      get tick() { return this[DRAFT].clock?.tick; },
      get delta() { return this[DRAFT].clock?.delta; },
      get simulationHz() { return this[DRAFT].clock?.simulationHz; },
      get ticksFor() { return (seconds: number) => ticksFor(seconds, this.simulationHz); },
      get rest() { return () => { this[DRAFT].rest = true; }; },
      get recordTrace() {
        if (this[DRAFT].quiet) return unseen;
        const scalar = (n: unknown): Trace => Array.isArray(n) ? n.map(scalar) : typeof n === "number" && Number.isFinite(n) || typeof n === "boolean" ? n : null;
        return (input: unknown, output: unknown) => { this[DRAFT].point = [this.tick / this.simulationHz, scalar(input), scalar(output)]; };
      },
    },
  } satisfies Table<object> & ThisType<Able>;
  type Flag = Exclude<keyof typeof abilities, "every">;

  class Past {
    readonly #raw: Memory; readonly #inputs: (values: Results) => Results; readonly #outputs: (values: Results) => Results;
    constructor(raw: Memory, inputs: (values: Results) => Results, outputs: (values: Results) => Results) {
      this.#raw = raw;
      this.#inputs = inputs;
      this.#outputs = outputs;
      Object.freeze(this);
    }
    get inputs() { return this.#inputs(this.#raw.inputs); }
    get outputs() { return this.#outputs(this.#raw.outputs); }
    get config() { return this.#raw.config; }
    get state() { return this.#raw.state; }
  }

  for (const members of Object.values(abilities))
    for (const name of Object.keys(denied))
      if (Object.hasOwn(members, name)) Object.defineProperty(members, name, { get: () => () => { throw denied[name]; } });

  const write = (flag: Flag) => `write ${flag}: true into the node to get it`;
  const wanting: Readonly<Record<Flag, string>> = {
    remembers: write("remembers"), everyTick: write("everyTick"), speaker: write("speaker"), drives: write("drives"), saves: write("saves"),
    ahead: "write ahead with the name of an input into the node to get it", answers: "only a node with connect gets it", background: "only an async execute gets it",
  };
  const lacks = new Map<string, object>();
  function lacking(def: Instance) {
    const flags = (Object.keys(wanting) as Flag[]).filter(flag => !def[flag]), key = flags.join();
    let all = lacks.get(key);
    if (!all) {
      all = Object.create(null) as object;
      for (const flag of flags) for (const name of [...Object.keys(abilities[flag]), ...flag === "remembers" ? ["previous"] : []])
        Object.defineProperty(all, name, { get() { fail(name, def.background && barred[flag] || wanting[flag]); } });
      lacks.set(key, all);
    }
    return all;
  }

  function able(base: object, { remembers, background, speaker, drives, saves, everyTick, answers, ahead }: Instance) {
    const able: Table<unknown> = { every: true, background, speaker, drives, saves, everyTick, answers, ahead, remembers };
    for (const [name, members] of Object.entries(abilities))
      if (able[name]) Object.defineProperties(base, Object.getOwnPropertyDescriptors(members));
    return base;
  }

  function opener(specs: Table<Kind>, names: Table<readonly string[]>): (values: Results) => Results {
    const long = new Set(longPorts(specs)), groups = Object.keys(names).filter(key => !names[key].length || names[key].some(name => long.has(name)));
    const keys = [...long.difference(new Set(Object.values(names).flat())), ...groups], kindOf = (key: string) => specs[names[key][0]] ?? any();
    if (!keys.length) return values => values;
    return values => lists.view(values, (value, key) => groups.includes(key) ? (value as readonly unknown[]).map(item => hand(kindOf(key), item)) : hand(specs[key], value), keys, key => !tabled(specs[key]));
  }

  function contextOf(def: Instance, config: Config, wants: Table<Kind>, gives: Table<Kind>): Contexts {
    const { remembers, names } = def, groups = Object.keys(names), long = longPorts(wants).length > 0 || groups.length > 0 || remembers && longPorts(gives).length > 0;
    const bundle = bundler(names), open = opener(wants, names), give = opener(gives, {}), take = (values: Results) => open(bundle(values));
    const taught = (values: Results) => open(bundler(Object.fromEntries(groups.map(key => [key, Object.keys(values).filter(memberOf(key))])))(values));
    function Context(this: { inputs: Results; previous?: Memory | Past | null; [DRAFT]: Draft }, inputs: Results, clock: Clock | null, previous: Memory | null, draft: Draft) {
      this.inputs = long ? take(inputs) : inputs;
      if (remembers) this.previous = long && previous ? new Past(previous, taught, give) : previous;
      this[DRAFT] = draft;
      draft.clock = clock;
      draft.inputs = inputs;
      draft.last = previous;
    }
    Context.prototype = able(Object.create(lacking(def), Object.getOwnPropertyDescriptors({ config, names, connected: def.connected })), def);
    return Context as unknown as Contexts;
  }

  function swiftOf(def: Instance, config: Config) {
    const less = lacking(def), base = able(Object.create(less, Object.getOwnPropertyDescriptors({ config, names: def.names, connected: def.connected })), def);
    return (clock: Clock | null, draft: Draft) => {
      const context: Results = Object.create(base, { [DRAFT]: { value: draft } }), given: Record<string, unknown> = Object.create(less);
      given.inputs = null;
      if (def.remembers) given.previous = null;
      draft.clock = clock;
      if (watch.node) watch.node.draft = draft;
      for (const name in base) given[name] = context[name];
      return given;
    };
  }

  function standing({ remembers }: Instance): NonNullable<Step["stands"]> {
    return (value, { inputs = {}, last, state }) => value === null && Object.values(inputs).includes(null) &&
      (!remembers || !!last && sameValue(last.inputs, inputs) && sameValue(last.state, state));
  }

  function runNode({ def, Context, stands }: Runner, inputs: Results, outputs: Table<Kind>, clock: Clock | null, previous: Memory | null = null, draft: Draft = {}): Results | Promise<Results> {
    let value: unknown;
    sound.begin();
    if (watch.node) watch.node.draft = draft;
    if (def.saves) draft.saver = savers.here();
    try {
      value = def.execute(Object.freeze(new Context(inputs, clock, previous, draft)));
    } catch (error) {
      lists.settle();
      throw error;
    }
    if (def.background)
      return (value as Promise<unknown>).then(value => endRun(def, outputs, value, draft.loose), error => {
        lists.settle();
        throw error;
      });
    draft.rest ||= !!stands?.(value, draft);
    return endRun(def, outputs, value, draft.loose);
  }

  const spoiled = () => fail("inputs", "a node must not change a list that it gets. Change a copy, such as [...list]");

  function endRun(def: Def, outputs: Table<Kind>, value: unknown, loose: Draft["loose"]) {
    if (!lists.settle(def)) spoiled();
    return checkedOutputs(outputs, value, loose);
  }

  function localValues(raw: Results, locals: Config, wired: ReadonlySet<string>) {
    const values: Record<string, unknown> = { ...raw };
    for (const [key, value] of Object.entries(locals)) {
      if (!wired.has(key)) values[key] = value;
    }
    return values;
  }

  function resolveValues(step: Step, raw: readonly unknown[], refused?: unknown[]): Results {
    const values: Record<string, unknown> = { ...step.fixed };
    for (let i = 0; i < raw.length; i++) {
      const [name] = step.wires[i], turn = step.turns[name];
      let value = turn ? lists.turn(turn, raw[i]) : raw[i];
      if (value !== null && step.single.has(name)) value = lists.sole(value);
      value = limited(step.limits[name], value);
      values[name] = step.parts.has(name) || typeof value !== "object" && !step.unsure.has(name) ? value
        : items.mend(step, name, value, refused);
    }
    return Object.freeze(values);
  }

  let serial = 0;
  function buildPlan(order: readonly string[], changed: readonly Entry[], previous?: { readonly plan: Plan }, heard?: (setting: string) => void) {
    const entries = new Map(changed.map(entry => [entry.id, entry]));
    const plan: Plan = new Map();
    for (const id of order) {
      const old = previous?.plan.get(id);
      const entry = entries.get(id);
      if (!entry) {
        plan.set(id, old ?? fail(id, "missing plan entry"));
        continue;
      }
      const { kind, sources, actual: shapes, typed, held = [], unsure = [], single = [], turns = {}, spread = [], doors = [], ring = false, interface: spec } = entry;
      const { config, groups, labels, words, refused, ...ports } = spec, connected = Object.freeze(Object.keys(sources)), inputs = mapRecord(spec.inputs, "inputs", common), outputs = mapRecord(spec.outputs, "outputs", common);
      const known = definitions.get(kind) ?? fail(kind, "unknown node kind"), { slots: own, values, judge, facts: { types, def: { names } } } = declared(known, config, [...connected, ...Object.keys(inputs)], typed);
      const def: Instance = { ...known, names, connected };
      const bindings = Object.keys(inputs).map((name): readonly [string, Source | null] => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      freezeTree([shapes, config]);
      const slots = mapRecord(own, "inputs", slot => ({ ...slot, kind: common(slot.kind) }));
      const limits = Object.fromEntries(connected.map(name => [name, common(spread.filter(ports => ports.includes(name)).reduce<Kind>(kind => array(kind), slots[name].kind))]));
      const structure = JSON.stringify([kind, sources, held, ring, ports, Object.keys(values), Object.keys(groups), def.open && Object.values(slots).map(({ kind }) => kind), shapes, typed, spread, single, turns]);
      const reusable = old?.structure === structure && (old.timeout || def.connect ? sameValue(old.values, values) : old.media.reads.fits(values)) ? old : undefined, media = reusable?.media ?? {
        reads: reading(values, heard), timed: false, last: null, look: def.preview === old?.def.preview ? old?.media.look : undefined,
      };
      media.reads.follow(values);
      const stands = def.everyTick ? standing(def) : undefined;
      const self: Runner = { def, Context: contextOf(def, media.reads.config, inputs, outputs), stands };
      const holds = def.background ? [] : def.remembers ? Object.keys(outputs) : held;
      function run(values: Results, clock: Clock | null, previous: Memory | null, draft: Draft) {
        const result = runNode(self, values, outputs, clock, previous, draft);
        for (const port of holds) pictures.hold((result as Results)[port]);
        if (def.remembers && draft.state) pictures.remember(id, draft.state, previous?.state ?? null);
        return result;
      }

      const calm = !def.background && !def.speaker && !def.drives && !def.saves && !def.connect, stateless = calm && !holds.length && !def.everyTick && !def.remembers;
      const signature = entry.signature ?? reusable?.signature ?? String(++serial), same = !!reusable && sameValue(reusable.config, config);
      const free = (name: string, value: unknown = null) => value === null && slots[name].free ? undefined : value, shown = ([name]: readonly [string, unknown]) => ![...spec.unused ?? [], ...spec.stray ?? []].includes(name);
      const locals = Object.freeze(Object.fromEntries(Object.entries(spec.locals ?? {}).filter(shown).map(([name, value]) => [name, free(name, freezeTree(value))])));
      const wired = new Set(def.connected);
      const step: Step = {
        id, kind,
        held,
        late: new Set(Object.keys(sources).filter(name => sources[name].late)),
        ring,
        spread,
        doors,
        wants: inputs,
        labels: labels.inputs,
        roles: spec.roles ?? {},
        bindings,
        wires: bindings.filter((binding): binding is Wire => !!binding[1]),
        fixed: localValues(Object.fromEntries(bindings.filter(shown).map(([name]) => [name, wired.has(name) ? null : free(name)])), locals, wired),
        def,
        swift: calm && spread.length === 1 &&
          !(def.remembers && (Object.keys(groups).length || longPorts(inputs).some(name => !spread[0].includes(name)))) && swiftOf(def, media.reads.config),
        alone: stateless ? run : undefined,
        locals,
        fields: new Set(Object.keys(spec.locals ?? {})),
        wired,
        parts: new Set(spread.flat()),
        unsure: new Set(unsure),
        single: new Set(single),
        turns: Object.assign(Object.create(null), turns),
        seen: Object.create(null),
        run,
        stands,
        structure,
        signature,
        sink: Object.keys(outputs).length === 0 && !def.window || def.saves,
        layout: same && sameValue(reusable.doors, doors) ? reusable.layout : undefined,
        clockTick: reusable?.clockTick,
        timeout: reusable?.timeout,
        displayTimeout: reusable?.displayTimeout,
        past: reusable?.past,
        media,
        groups,
        config,
        values,
        slots,
        limits,
        types,
        judge,
        shapes,
        outputs,
        entry: { ...entry, signature },
      };
      if (step.displayTimeout && !same) retry(step, "displayTimeout");
      if (spread.length) step.run = items.spread(step, step.run);
      plan.set(id, step);
    }
    let index = 0;
    for (const step of plan.values()) step.index = index++;
    return plan;
  }

  const isLate = (error: unknown) => troubleOf(error).passing === "late";
  function excuse(draft: { passing?: Passing }, error: unknown, clock: Clock | null | undefined) {
    const { passing: passes } = troubleOf(error);
    if (passes === "late") {
      draft.passing = { late: true, trouble: error as Fault, until: clock?.tick ?? 0 };
      return;
    }
    const text = trace(error);
    if (passes) draft.passing = { error: text, until: clock ? clock.tick + clock.simulationHz / 2 : 0 };
    return text;
  }

  const TRACE_SECONDS = 4;

  const proven = new WeakMap<object, Proofs>();
  let latest: Proofs | undefined;
  const proofs = {
    take() {
      const holder = watch.node ?? watch.run, own = holder?.proofs;
      if (own) holder.proofs = undefined;
      return own;
    },
    give(own: ReadonlySet<object>) {
      const holder = watch.node ?? watch.run;
      if (holder) holder.proofs = holder.proofs?.union(own) ?? new Set(own);
    },
    of: (held?: object | null) => watch.run ? latest : held ? proven.get(held) : undefined,
    keep(held: object, rows: Proofs) {
      if (watch.run) latest = rows;
      else proven.set(held, rows);
    },
  };
  const items = make.items({ proofs, weaver, lists, rowsOf, empties, sameValue, emptyOutputs, freezeTree, troubleOf, excuse, admit, valued, hand, spoiled, pictures, spot: sound.spot, outside, clocks });

  function evaluate(step: Step, raw: readonly unknown[], old: Sample | undefined, clock: Clock, strict: boolean, state: Ticking): Sample {
    const refused: unknown[] = [], inputs = resolveValues(step, raw, refused);
    if (step.def.connect && !step.def.answers) {
      const sample: { -readonly [K in keyof Sample]: Sample[K] } = { raw, inputs, value: old?.value ?? emptyOutputs(step.outputs) };
      try {
        if (refused.length) throw refused[0];
        pictures.land(inputs);
        sample.rows = step.spread.length ? items.rows(step, inputs) : [inputs];
      } catch (error) {
        if (isLate(error)) throw error;
        if (strict) throw strictly(step, error);
        sample.error = excuse(sample, error, clock);
      }
      return sample;
    }
    if (step.def.background && !strict && refused.length)
      return { raw, inputs, value: emptyOutputs(step.outputs), error: trace(refused[0]), refused: true };
    const last = () => {
      const stood = old?.stood ?? (old && { inputs: old.inputs, value: old.value });
      return { stood, value: stood ? items.carried(step, stood.value, stood.inputs, inputs) : emptyOutputs(step.outputs) };
    };
    if (step.def.background && !strict)
      return { raw, inputs, ...last(), error: old?.error, job: old?.job ?? { id: step.id } };
    if (step.def.heavy && !strict && !refused.length && sizeOf(inputs, true) >= step.def.heavy)
      return { raw, inputs, ...last(), error: old?.error, job: old?.job ?? { id: step.id }, previous: old?.previous ?? null };
    const start = probe.on ? probe.now() : 0;
    const previous = old?.previous ?? null, spread = step.spread.length > 0;
    const notes: (() => void)[] = [], draft: Draft = { notes, state: previous?.state ?? null, came: old?.came, drawn: old?.drawn, ticking: state.ticking, rest: false };
    function act() {
      const acts = notes.splice(0);
      if (!watch.acts) return carry(acts);
      watch.acts.push(...acts);
      return null;
    }
    if (spread) draft.fresh = !!(old?.timed || step.media.timed || state.force && !step.def.background);
    const { tick } = clock;
    let timeout: Timeout | undefined;
    if (step.timeout) {
      if (mustWait(step, raw, old, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    const { media } = step, before = media.last, frame = media.last = enter(step, raw, { clock, draft });
    if (!step.def.background) sound.enter(step.id, !!watch.acts);
    clocks.enter(tick, clock.simulationHz);
    try {
      if (refused.length) throw refused[0];
      if (timeout) throw new Retold(timeout.error);
      const value = step.def.background ? wait(step, inputs, clock, draft, previous)
        : Object.freeze(kept(step.run(inputs, clock, previous, draft) as Results, old?.value));
      if (strict && draft.fault) throw new Retold(draft.fault);
      if (step.def.saves && !draft.idle) notes.push(() => savers.ran(step.id, frame.start));
      const trouble = act();
      if (trouble) throw trouble.error;
      outside().saw(step.id, draft.files);
      let tracePoints = old?.traced === items.picks ? old.tracePoints : undefined;
      if (!strict && draft.point) {
        const points = tracePoints ?? [];
        const left = draft.point[0] - TRACE_SECONDS;
        let first = Math.max(0, points.length - 511);
        while (first + 1 < points.length && points[first + 1][0] <= left) first++;
        tracePoints = [...points.slice(first), draft.point];
      }
      [media.proofs, media.checked] = [frame.proofs, undefined];
      const passing = draft.passing ?? (old?.passing && old.passing.until > tick ? old.passing : undefined);
      const taken = spread && draft.inputs || inputs;
      return {
        raw, inputs: taken, value, error: draft.fault ?? passing?.error, passing,
        tick, timed: clocks.leave() || !!draft.timed, due: draft.due, tracePoints, traced: items.picks, told: draft.told, recorded: draft.recorded, played: draft.played, driven: draft.driven, drawn: draft.drawn, rest: draft.rest,
          ...step.def.answers && { came: old?.came, rows: spread ? items.rows(step, inputs) : [inputs] },
        previous: step.def.remembers || spread
          ? Object.freeze({ inputs: taken, outputs: value, config: step.values, state: draft.state }) : null,
      };
    } catch (error) {
      if (strict && !isLate(error)) throw strictly(step, error);
      const timed = clocks.leave();
      if (isLate(error)) {
        media.last = before;
        if (frame.proofs && !(media.checked && frame.proofs.isSubsetOf(media.checked))) media.checked = frame.proofs;
        throw error;
      }
      if (!troubleOf(error).passing) outside().lost([]);
      act();
      outside().saw(step.id, draft.files);
      const text = excuse(draft, error, clock);
      return { raw, inputs, previous: troubleOf(error).passing === "gone" ? null : previous, tick, timed: timeout ? timeout.timed : timed, value: emptyOutputs(step.outputs),
        tracePoints: old?.tracePoints, traced: old?.traced, error: timeout?.error ?? text, timeout, passing: draft.passing, drawn: old?.drawn };
    } finally {
      if (probe.on) probe.add("execute", step.id, start);
      sound.leave(!!watch.acts);
      leave(null);
    }
  }

  return {
    carry, note, stuckAt, enter, leave, each, disable, retry, LIVE, warned, devices, sound, reels, viewer, film, eyes, savers, namesOf, contextOf, runNode, spoiled, localValues,
    resolveValues, buildPlan, excuse, evaluate, items, TRACE_SECONDS, keepLook,
  };
};
