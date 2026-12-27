import type { Kind, Sound, Table } from "../libraries/core/index.ts";
import type { Clock, Config, Draft, Effects, Entry, Fail, Fault, Frame, Instance, Kinds, Media, Memory, Plan, Results, Runner, Sample, Shared, Show, Source, Step, Timeout, Values, Wire } from "./types.ts";

type Proofs = readonly (ReadonlySet<object> | undefined)[];
interface Ticking { readonly edited?: boolean; readonly ticking?: boolean }

export default (api: Shared & Values & Kinds & Media) => {
  "use strict";
  const {
    core: { array }, weaver, programs, office, lists, watch, probe, clocks, sharing, graphics, Retold, seconds, troubleOf, tookTooLong, resolve, disk, denied = {}, make, graph, outside, wait, definitions, declared,
    sameValues, copy, resource, trace, strictly, emptyOutputs, mapRecord, closures, snapshot, common, limited, Reading, Handed, Recalled, portsOf, hand, pairOf,
    longPorts, answerOf, checkedOutputs, admit, sizeOf, kept, pictures, sameValue, bundler, recording = () => null,
  } = api, fail: Fail = api.fail;
  const { freezeTree } = lists;
  let now = 0;
  function enter(step: Step, raw: readonly unknown[] | undefined, { clock, data, display = false, cache, draft, look, all }: Partial<Pick<Frame, "clock" | "data" | "display" | "cache" | "draft" | "look" | "all">>) {
    const frame: Frame = { step, id: step.id, raw, clock, data, display, shut: display, cache, draft, look, all, start: now || clocks.wall(), inner: 0, rested: watch.node?.rested ?? watch.rested };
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
    const data = frame?.data, progress = data ?? watch.finished;
    const guilty = frame && clocks.wall() - frame.start - frame.inner - watch.starved >= 0.9 * watch.budget;
    if (!guilty && !seen.has(progress)) {
      seen.add(progress);
      if (data) try { each([data], data => data.read()); } catch {}
      return;
    }
    const step = frame && graph.live.plan.get(frame.id);
    if (!step) throw error;
    if (frame.look) return keepLook(step, frame, stopped(step, `function ${frame.look.name}`));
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
    const same = sameValues(raw, timeout.raw), clock = !!timeout.timed;
    if (!same && old?.raw && !sameValues(raw, old.raw)) {
      if (edited && !(ticking && timeout.moving)) return false;
      if (!edited) timeout.moving = true;
    }
    timeout.waiting = (!same || clock) && timeout.wait < Infinity;
    return !timeout.waiting || clocks.wall() < timeout.until;
  }

  function keepLook({ media }: Step, { start, look, draft, clock }: Pick<Frame, "start" | "look" | "draft" | "clock">, fault: string | null = null, timed = false) {
    if (!look) return;
    const effects = draft?.effects;
    const { name, basis, made = null } = look, at = clocks.wall(), took = at - start, cost = Math.min(took, media.looks?.[name]?.took ?? 0);
    (media.looks ??= {})[name] = { basis, made, fault, at, took, cost, drawn: effects?.drawn, late: !!effects?.late || !!effects?.passing, waits: !!effects?.late, moment: timed ? clock?.tick : undefined };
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

  function own(name: string, flag?: "speaker" | "drives" | "saves" | "ahead" | "answers" | "background") {
    const draft = watch.node?.draft?.runner ? watch.node.draft : fail(name, "only execute can use it");
    if (flag && !draft.runner?.def[flag]) fail(name, flag === "background" ? "only an async execute can use it" : `write ${flag} into the node to use it`);
    return draft;
  }
  const effectsOf = (draft: Draft): Effects => draft.effects ??= {};
  function brought(name: string, input: string) {
    const { inputs, runner } = own(name);
    runner?.media.reads.note(input);
    return inputs?.[input];
  }
  const namesOf = (groups: Table<{ readonly members: readonly string[] }>): Table<readonly string[]> => freezeTree(Object.fromEntries(Object.entries(groups).map(([key, { members }]) => [key, [...members]])));
  const tools: Record<string, (...given: never[]) => unknown> = {
    all() {
      clocks.available();
      const { all, draft } = watch.node ?? {};
      if (all) return all();
      if (!draft) fail("all", "only the functions of a node can use it");
      const [given, last] = pairOf(draft)();
      const inputs = new Handed(), memory = new Handed();
      const pair = Proxy.revocable([inputs.open(given), memory.open(last)], {});
      const guard = new Proxy({}, { get() { void inputs.current; } });
      (draft.close ??= []).push(() => { inputs.close(); memory.close(); pair.revoke(); });
      return new Proxy(pair.proxy, guard);
    },
    plot() {
      const draft = items.selected(watch.node?.draft);
      if (draft && !graph.compiled) return draft.curve ??= { picks: items.picks };
    },
    forward: (input: string) => brought("forward", input),
    column: (input: string, field: string, type?: string) => lists.open(lists.columnOf(brought("column", input), field, type)),
    listen(value: Sound | null) {
      const { clock } = watch.node ?? {};
      if (!clock || own("listen").runner?.def.background) fail("listen", "only execute can listen to a sound, and not in the background");
      if (value === null) return null;
      clocks.note();
      return sound.listen(value, clock.tick);
    },
    openSound: sound.open, openFilm: film.open, openLive: eyes.open,
    exporting: () => !!(graph.compiled || own("exporting").film),
    play(sound: unknown, device: string | null = null) { (effectsOf(own("play", "speaker")).played ??= []).push({ sound, device }); },
    drive(control: string, value: unknown) {
      if (typeof control !== "string") fail("drive", "expected the name of a control");
      (effectsOf(own("drive", "drives")).driven ??= []).push([control, freezeTree(snapshot(value, "drive"))]);
    },
    saver: () => own("saver", "saves").saver,
    recorded: () => recording(watch.node?.id),
    record(make: () => unknown) { own("record", "ahead").recorded = make; },
    arrived: () => own("arrived", "answers").came ?? null,
    signal: () => { clocks.available(); outside().heed(); return own("signal", "background").signal; },
    again: () => !!own("again", "background").again,
    report(value: Results) {
      const draft = own("report", "background");
      draft.told = { ...draft.told, ...snapshot(value, "report", true) as Results };
      draft.report?.(draft.told);
    },
    watchFile(path: string) {
      if (typeof path !== "string" || !path.trim()) fail("watchFile", "expected the path of a file or a folder");
      const files = effectsOf(own("watchFile", "background")).files ??= new Map(), file = resolve(path.trim());
      if (!files.has(file)) files.set(file, disk.stamp(file));
      return file;
    },
    againIn(seconds: number) {
      if (!(seconds >= 0)) fail("againIn", "expected a number of seconds");
      const draft = own("againIn", "background"), { film } = draft, effects = effectsOf(draft);
      effects.due = Math.min(effects.due ?? Infinity, film ? film.tick + Math.max(1, ticksFor(seconds, film.hz)) : clocks.now() + 1000 * seconds);
    },
    warn(text: string) {
      if (typeof text !== "string" || !text.trim()) fail("warn", "expected a text");
      if (graph.compiled || own("warn").film) warned.push([watch.node?.id, text]);
    },
  };
  for (const name of Object.keys(denied)) if (Object.hasOwn(tools, name)) tools[name] = () => { throw denied[name]; };

  function close(draft: Draft, hands: Runner["hands"]) {
    hands.close();
    if (draft.close) {
      for (const revoke of draft.close) revoke();
      draft.close.length = 0;
    }
  }

  const none: Memory = { inputs: Object.freeze({}), outputs: {}, state: null };
  function handing({ def: { names }, wants, outputs, media }: Pick<Runner, "wants" | "outputs" | "media"> & { readonly def: Pick<Instance, "names"> }) {
    const bundle = bundler(names), grouped = Object.keys(names).length > 0, bundled = new WeakMap<Results, Results>();
    const long = longPorts(wants), members = new Set(Object.values(names).flat()), bunches = new Set(Object.keys(names).filter(key => names[key].some(name => long.includes(name))));
    const taken = new Map(long.filter(name => !members.has(name)).map(name => [name, wants[name]])), held = new Map([...taken].filter(([name]) => !Object.hasOwn(outputs, name)).concat(longPorts(outputs).map(name => [name, outputs[name]])));
    function bunch(inputs: Results, before?: Results | null) {
      if (!grouped || inputs === none.inputs) return inputs;
      let known = bundled.get(inputs);
      if (!known) bundled.set(inputs, known = bundle(inputs, before));
      return known;
    }
    const groups = new WeakMap<object, Results>();
    const giving = (specs: ReadonlyMap<string, Kind>) => (value: object, name: string) => {
      const spec = specs.get(name);
      if (!bunches.has(name)) return spec ? hand(spec, value) : lists.open(value);
      let known = groups.get(value);
      if (!known) groups.set(value, known = lists.view(value as Results, (item, name) => hand(wants[name], item)));
      return known;
    };
    function echo(name: string, before: unknown, given: Results = none.inputs) {
      if (!Object.hasOwn(given, name) || Object.hasOwn(outputs, name)) return;
      const now = given[name];
      media.reads.note(name);
      if (now !== before && !sameValue(now, before)) clocks.echo();
    }
    const given = new Handed(name => media.reads.note(name), giving(taken)), open = giving(held);
    const recalled = new Recalled(outputs, (name, { memory, brought }) => {
      if (!media.remembers) media.reads.heard?.("");
      media.remembers = true;
      if (Object.hasOwn(brought, name)) echo(name, bunch(memory.inputs)[name], brought);
    }, open, bunch);
    const past = { memory: none, brought: none.inputs };
    let remote: InstanceType<typeof Handed> | undefined;
    function last(memory: Memory | null, worker = false, inputs: Results = none.inputs) {
      if (!worker) {
        past.memory = memory ?? none;
        past.brought = grouped ? bunch(inputs) : inputs;
        return recalled.open(past);
      }
      const values: Record<string, unknown> = memory ? { ...bunch(memory.inputs), ...memory.outputs, ...memory.state as Results } : {};
      for (const name in values) {
        const value = values[name];
        if (value && typeof value === "object") values[name] = open(value, name);
      }
      remote = new Handed();
      return remote.open(values);
    }
    return {
      echo,
      last,
      close() {
        given.close();
        recalled.close();
        remote?.close();
        past.memory = none;
        past.brought = none.inputs;
      },
      give(inputs: Results, previous: Memory | null) {
        const brought = grouped ? bunch(inputs, previous && bunch(previous.inputs)) : inputs;
        return given.open(brought);
      },
    };
  }

  function runNode(runner: Runner, inputs: Results, previous: Memory | null = null, draft: Draft = {}): Results | Promise<Results> {
    const { def } = runner, hands = def.background ? handing(runner) : runner.hands;
    sound.begin();
    if (!draft.outer) {
      draft.runner = runner;
      draft.inputs = inputs;
    }
    runner.media.remembers ??= def.background && def.execute.length > 1;
    if (def.background && runner.media.remembers) runner.media.reads.heard?.("");
    if (watch.node) watch.node.draft = draft;
    if (def.saves) draft.saver = savers.here();
    const given = hands.give(inputs, previous), last = hands.last(previous, def.background, inputs);
    if (!draft.whole) draft.both = [given, last];
    let answer: unknown;
    try {
      answer = def.execute(given, last);
    } catch (error) {
      close(draft, hands);
      throw error;
    }
    if (def.background)
      return (answer as Promise<unknown>).then(answer => endRun(runner, answer, previous, draft, hands), error => { close(draft, hands); throw error; });
    return endRun(runner, answer, previous, draft, hands);
  }

  function lookWith(runner: Runner, show: Show, inputs: Results, memory: Memory) {
    const hands = handing({ ...runner, media: { ...runner.media, reads: new Reading([]), remembers: true } });
    const both = [hands.give({ ...inputs }, memory), hands.last(memory)] as const;
    return { both, make: () => snapshot(show(...both) ?? null, "display", true) };
  }

  function endRun(runner: Runner, answer: unknown, previous: Memory | null, draft: Draft, hands: Runner["hands"]) {
    const { media, outputs } = runner;
    let given: unknown;
    try {
      given = answerOf(answer);
    } finally {
      close(draft, hands);
    }
    const value = checkedOutputs(outputs, given, previous, draft, media);
    const state = draft.state = remembered(runner, draft.told ? { ...draft.told, ...given as Results } : given, previous?.state as Results | null, draft);
    if (media.makes && previous) note(() => shorten(previous, state));
    return value;
  }

  const madeOver = new WeakMap<object, Memory>();
  function functionsIn(state: unknown) {
    const found = new Set<object>();
    function visit(value: unknown) {
      if (typeof value === "function") found.add(value);
      else if (closures.has(value as object)) Object.values(value as object).forEach(visit);
    }
    Object.values((state ?? {}) as Results).forEach(visit);
    return found;
  }
  function released(value: unknown, name: string): unknown {
    if (typeof value === "function") return spent(name);
    if (!closures.has(value as object)) return value;
    return Object.freeze(Array.isArray(value) ? value.map(item => released(item, name)) : mapRecord(value as Results, name, released));
  }
  const spent = (name: string) => () => fail(name, "a function in last can use what its own run held, but no function from before it");
  function shorten(previous: Memory, state: unknown) {
    const stand = functionsIn(state), needed = new Set<Memory>();
    for (const made of stand) {
      if (!madeOver.has(made)) madeOver.set(made, previous);
      needed.add(madeOver.get(made) ?? previous);
    }
    for (const made of functionsIn(previous.state)) {
      const memory = stand.has(made) ? undefined : madeOver.get(made);
      if (memory && !needed.has(memory)) memory.state = Object.freeze(mapRecord((memory.state ?? {}) as Results, "last", released));
    }
  }

  function remembered({ id, outputs, slots, def, media }: Runner, answer: unknown, old: Results | null = null, draft: Draft): Results | null {
    let state: Record<string, unknown> | null = null, grows = false;
    if (answer) for (const name in answer) {
      if (Object.hasOwn(outputs, name)) continue;
      const value = (answer as Results)[name];
      if (value === undefined) continue;
      if (Object.hasOwn(slots, name) || Object.hasOwn(def.names, name)) fail(name, "execute cannot change an input or a setting");
      if (name === "error" && value !== null && typeof value !== "string") fail(name, "expected a sentence, or null");
      const kept = snapshot(value, name, media), was = old?.[name];
      if (kept === was) continue;
      grows ||= typeof was !== "number" || typeof kept !== "number";
      (state ??= { ...old })[name] = typeof kept === "object" && sameValue(kept, was) ? was : kept;
      media.stores = true;
    }
    const now = state && !draft.outer ? Object.freeze(state) : state ?? old;
    if (state && grows) pictures.remember(id, now, old);
    if (!draft.outer) draft.error = (now?.error ?? undefined) as string | undefined;
    return now;
  }

  function localValues(raw: Results, locals: Config, wired: ReadonlySet<string>) {
    const values: Record<string, unknown> = { ...raw };
    for (const [key, value] of Object.entries(locals)) {
      if (!wired.has(key)) values[key] = value;
    }
    return values;
  }

  function resolveValues(step: Step, raw: readonly unknown[], old?: Sample, refused?: unknown[]): Results {
    const values: Record<string, unknown> = { ...step.fixed }, before = old?.refused || !old?.raw ? undefined : old.now ?? old.raw;
    for (let i = 0; i < raw.length; i++) {
      const [name, from] = step.wires[i], turn = step.turns[name];
      if (before && old?.inputs && !from.late && raw[i] === before[i] && !step.parts.has(name)) {
        values[name] = old.inputs[name];
        continue;
      }
      let value = turn ? lists.turn(turn, raw[i]) : raw[i];
      if (value !== null && step.single.has(name)) value = lists.sole(value);
      value = limited(step.limits[name], value);
      values[name] = step.parts.has(name) || typeof value !== "object" && !step.unsure.has(name) ? value
        : items.mend(step, name, value, refused);
    }
    return values;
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
      const { config, groups, labels, words, refused, locals: own = {}, ...ports } = spec, connected = Object.freeze(Object.keys(sources)), inputs = mapRecord(spec.inputs, "inputs", common), outputs = mapRecord(spec.outputs, "outputs", common);
      const known = definitions.get(kind) ?? fail(kind, "unknown node kind"), { slots: declares, values, judge, facts: { types, def: { names } } } = declared(known, config, [...connected, ...Object.keys(inputs)], typed);
      const def: Instance = { ...known, names, connected };
      const bindings = Object.keys(inputs).map((name): readonly [string, Source | null] => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      freezeTree([shapes, config]);
      const slots = mapRecord(declares, "inputs", slot => ({ ...slot, kind: common(slot.kind) }));
      const limits = Object.fromEntries(connected.map(name => [name, common(spread.filter(ports => ports.includes(name)).reduce<Kind>(kind => array(kind), slots[name].kind))]));
      const settings: Config = Object.freeze(Object.fromEntries(Object.entries(values).filter(([name]) => !Object.hasOwn(inputs, name) || spec.stray?.includes(name))));
      const structure = JSON.stringify([kind, sources, held, ring, ports, Object.keys(settings), Object.keys(groups), def.open && Object.values(slots).map(({ kind }) => kind), shapes, typed, spread, single, turns]);
      const alike = old?.structure === structure && old.def.execute === def.execute ? old : undefined, reusable = alike && (alike.timeout || def.connect ? sameValue(alike.values, values) : alike.media.reads.fits(alike.values, values)) ? alike : undefined;
      const members = new Set(Object.values(names).flat());
      const media: Step["media"] = reusable?.media ?? {
        reads: alike?.media.reads ?? new Reading([...Object.keys(settings), ...Object.keys(inputs).filter(name => !members.has(name)), ...Object.keys(names)], heard),
        remembers: alike?.media.remembers, stores: alike?.media.stores, last: null, looks: def.execute === old?.def.execute ? old?.media.looks : undefined,
      };
      const runner: Runner = { id, def, slots, wants: inputs, outputs, media, hands: handing({ def, wants: inputs, outputs, media }) };
      const all = Object.keys(outputs);
      function run(values: Results, previous: Memory | null, draft: Draft) {
        const result = runNode(runner, values, previous, draft);
        if (def.background) return result;
        for (const port of media.remembers ? all : held) pictures.hold(draft.columns ? draft.columns[port]?.[draft.at!] : (result as Results)[port]);
        return result;
      }

      const calm = !def.background && !def.speaker && !def.drives && !def.saves && !def.connect;
      const signature = entry.signature ?? reusable?.signature ?? String(++serial), same = !!reusable && sameValue(reusable.config, config);
      const free = (name: string, value: unknown = null) => value === null && slots[name].free ? undefined : value, shown = ([name]: readonly [string, unknown]) => ![...spec.unused ?? [], ...spec.stray ?? []].includes(name);
      const locals = Object.freeze(Object.fromEntries(Object.entries(own).filter(shown).map(([name, value]) => [name, free(name, freezeTree(value))])));
      const wired = new Set(def.connected);
      const wires = bindings.filter((binding): binding is Wire => !!binding[1]), asked = Object.fromEntries([...Object.keys(settings), ...Object.keys(inputs)].map((name): readonly [string, string] => [name, name]).concat( Object.entries(def.names).flatMap(([key, names]) => names.map((name): readonly [string, string] => [name, key]))));
      const step: Step = {
        id, kind,
        asked,
        held,
        late: new Set(Object.keys(sources).filter(name => sources[name].late)),
        ring,
        spread,
        doors,
        wants: inputs,
        labels: labels.inputs,
        roles: spec.roles ?? {},
        bindings,
        wires,
        asks: wires.map(([name]) => asked[name]),
        fixed: { ...settings, ...localValues(Object.fromEntries(bindings.filter(shown).map(([name]) => [name, wired.has(name) ? null : free(name)])), locals, wired) },
        def,
        calm,
        alone: calm && !held.length ? run : undefined,
        runner,
        settings,
        locals,
        fields: new Set(Object.keys(own)),
        wired,
        parts: new Set(spread.flat()),
        unsure: new Set(unsure),
        single: new Set(single),
        turns: Object.assign(Object.create(null), turns),
        seen: Object.create(null),
        run,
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
  function excuse(draft: Pick<Effects, "late" | "passing">, error: unknown, clock: Clock | null | undefined) {
    if (error instanceof Retold && error.failed && error.by !== watch.node?.id) return;
    const { passing: passes } = troubleOf(error);
    if (passes === "late") {
      draft.late = true;
      return;
    }
    const text = trace(error);
    if (passes) draft.passing = { error: text, until: clock ? clock.tick + clock.hz / 2 : 0 };
    return text;
  }

  const proven = new WeakMap<object, Proofs>();
  let latest: Proofs | undefined;
  const proofs = {
    holder: () => watch.node ?? watch.run,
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
  const items = make.items({ proofs, weaver, lists, sameValue, emptyOutputs, freezeTree, troubleOf, excuse, admit, Handed, pictures, spot: sound.spot, outside, clocks, bundler, now: () => watch.moment ?? null });

  function sentBy(step: Step, inputs: Results) {
    const given = portsOf(step, inputs);
    return step.spread.length ? items.rows(step, given) : [given];
  }

  function act(notes: (() => void)[], all?: (() => void)[]) {
    const acts = notes.length ? notes.splice(0) : notes;
    if (!all) return carry(acts);
    all.push(...acts);
    return null;
  }

  function evaluate(step: Step, raw: readonly unknown[], old: Sample | undefined, clock: Clock, strict: boolean, state: Ticking): Sample {
    const refused: unknown[] = [], inputs = resolveValues(step, raw, old, refused), empty = () => emptyOutputs(step.outputs);
    if (step.def.connect && !step.def.answers) {
      const sample: { -readonly [K in keyof Sample]: Sample[K] } = { raw, inputs, value: old?.value ?? empty(), refused: refused.length > 0 };
      try {
        if (refused.length) throw refused[0];
        pictures.land(inputs);
        sample.rows = sentBy(step, inputs);
      } catch (error) {
        if (isLate(error)) throw error;
        if (strict) throw strictly(step, error);
        sample.error = excuse(sample, error, clock);
      }
      return sample;
    }
    const stays = () => old?.previous ? items.carried(step, old.previous.outputs, old.previous.inputs, inputs) : empty();
    if (step.def.background && !strict) return refused.length ? { raw, inputs, value: empty(), error: trace(refused[0]), refused: true, previous: old?.previous }
      : { raw, inputs, value: stays(), error: old?.error, job: old?.job ?? { id: step.id }, previous: old?.previous };
    if (step.def.heavy && !strict && !refused.length && sizeOf(inputs, true) >= step.def.heavy)
      return { raw, inputs, value: stays(), error: old?.error, job: old?.job ?? { id: step.id, previous: old?.previous }, previous: old?.previous ?? null };
    const start = probe.on ? probe.now() : 0, previous = old?.previous ?? null, spread = step.spread.length > 0, { tick } = clock;
    const notes: (() => void)[] = [], draft: Draft = { notes, state: previous?.state ?? null, came: old?.came, effects: old?.drawn === undefined ? undefined : { drawn: old.drawn }, ticking: state.ticking };
    if (old?.curve && (!spread || old.curve.picks === items.picks)) draft.curve = { ...old.curve };
    let timeout: Timeout | undefined;
    if (step.timeout) {
      if (mustWait(step, raw, old, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    const { media } = step, { reads, last: before } = media, frame = media.last = enter(step, raw, { clock, draft }), runs = !refused.length && !timeout;
    let whole = true;
    if (runs) reads.begin();
    if (!step.def.background) sound.enter(step.id, !!watch.acts);
    clocks.enter(clock);
    try {
      if (refused.length) throw refused[0];
      if (timeout) throw new Retold(timeout.error);
      const value = step.def.background ? wait(step, inputs, clock, draft, previous) : Object.freeze(kept(step.run(inputs, previous, draft) as Results, old?.value));
      if (strict && draft.fault) throw new Retold(draft.fault);
      if (strict && draft.error && draft.error !== old?.error) notes.push(() => { warned.push([step.id, draft.error as string]); });
      if (step.def.saves && !draft.idle) notes.push(() => savers.ran(step.id, frame.start));
      const trouble = act(notes, watch.acts);
      if (trouble) throw trouble.error;
      outside().saw(step.id, draft.effects?.files, draft.effects?.paths);
      [media.proofs, media.checked] = [frame.proofs, undefined];
      const { passing: reported, due, played, driven, drawn } = draft.effects ?? {};
      const passing = reported ?? (old?.passing && old.passing.until > tick ? old.passing : undefined);
      const taken = spread && draft.inputs || inputs;
      const sample: { -readonly [K in keyof Sample]: Sample[K] } = {
        raw, inputs: taken, value, error: draft.fault ?? passing?.error ?? draft.error, passing, curve: draft.curve,
        tick, timed: Math.max(clocks.leave(), draft.timed ?? 0), due, recorded: draft.recorded, played, driven, drawn,
        previous: { inputs: taken, outputs: value, state: draft.state ?? null },
      };
      if (!strict) sample.error = pictures.failedIn(value, step.id)?.message ?? sample.error;
      if (step.def.answers) [sample.came, sample.rows] = [old?.came, sentBy(step, inputs)];
      return sample;
    } catch (error) {
      if (strict && !isLate(error)) throw strictly(step, error);
      const timed = clocks.leave();
      if (isLate(error)) {
        whole = false;
        media.last = before;
        if (frame.proofs && !(media.checked && frame.proofs.isSubsetOf(media.checked))) media.checked = frame.proofs;
        throw error;
      }
      if (!troubleOf(error).passing) outside().lost([]);
      act(notes, watch.acts);
      outside().saw(step.id, draft.effects?.files, draft.effects?.paths);
      const text = excuse(draft.effects ??= {}, error, clock);
      return { raw, inputs, tick, timed: timeout ? timeout.timed : timed, value: empty(), refused: refused.length > 0, error: timeout?.error ?? text, timeout, passing: draft.effects.passing, drawn: old?.drawn,
        previous: troubleOf(error).passing === "gone" ? null : spread ? previous && { ...previous, outputs: empty(), state: previous.state && { ...previous.state, by: null } } : !previous && !runs ? null : { state: null, ...previous, ...runs && { inputs }, outputs: empty() } as Memory };
    } finally {
      reads.end(whole);
      if (probe.on) probe.add("execute", step.id, start);
      sound.leave(!!watch.acts);
      frame.draft = undefined;
      leave(null);
    }
  }

  return {
    carry, note, stuckAt, enter, leave, each, disable, retry, LIVE, warned, devices, sound, reels, viewer, film, eyes, savers, namesOf, handing, lookWith, stopped, runNode, localValues, tools,
    resolveValues, buildPlan, excuse, evaluate, items, keepLook,
  };
};
