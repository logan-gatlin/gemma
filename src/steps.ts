import { fileName, type RecordFields, type RecordSample } from "../libraries/core/internal.ts";
import type { Kind, Table } from "../libraries/core/index.ts";
import type { Clock, Config, Draft, Effects, Entry, Fail, Fault, Frame, Instance, Kinds, Media, Memory, Plan, Results, Runner, Sample, Shared, Show, Source, Spot, Step, Timeout, Owner, Values, Wire } from "./types.ts";

type Proofs = readonly (ReadonlySet<object> | undefined)[];
interface Ticking { readonly play?: { readonly id: string; readonly value: number }; readonly scope?: string; resume?: () => Sample | undefined; readonly exact?: boolean; readonly plan?: Plan; readonly edited?: boolean; readonly ticking?: boolean }

export default (api: Shared & Values & Kinds & Media) => {
  "use strict";
  const {
    core: { array }, weaver, programs, office, lists, watch, probe, clocks, sharing, graphics, Retold, seconds, troubleOf, tookTooLong, resolve, disk, denied = {}, make, graph, outside, wait, definitions, declared,
    atKey, sameValues, copy, resource, trace, strictly, emptyOutputs, mapRecord, closures, snapshot, common, limited, Reading, Handed, Recalled, hand, pairOf,
    longPorts, answerOf, checkedOutputs, admit, kept, pictures, sameValue, bundler, recording = () => null,
  } = api, fail: Fail = api.fail;
  const { freezeTree, dictionary } = lists, TRIES = 2;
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

  function each<T>(items: readonly T[], visit: (item: T, i: number) => void) {
    const { budget } = watch, slice = budget / 8;
    let i = 0;
    if (!watch.limited) {
      for (; i < items.length; i++) visit(items[i], i);
      return false;
    }
    const batch = () => {
      const start = now = clocks.wall();
      do {
        visit(items[i], i);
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
    const known = frame && graph.live.plan.get(frame.id);
    if (!known) throw error;
    const step = frame.display ? frame.step : known;
    if (frame.look) return keepLook(step, frame, stopped(step, `function ${frame.look.name}`), false, true);
    const timeout = disable(step, { ...frame, timed });
    data?.expire(timeout.error);
  }

  function stopped({ def: { title } }: Step, part?: string | false, limit = watch.budget) {
    const whose = part ? title ? `The ${part} of ${title}` : `This ${part}` : title ?? "This node";
    const what = limit === Infinity ? "never finished, so Gemma had to restart its engine" : `took longer than ${seconds(limit)} and was stopped`;
    return `${whose} ${what}. It ${part ? "is drawn" : "runs"} again when an input or a setting changes.`;
  }

  function disable(step: Step, { display, raw, timed, cache }: Partial<Pick<Frame, "display" | "raw" | "cache">> & Pick<Timeout, "timed">, stops = 0) {
    const key = display ? "displayTimeout" : "timeout", past = step.past?.[key], now = clocks.wall(), first = 5 * watch.budget;
    const again = past && !past.over && (past.tries || now < past.until + past.wait + (display ? first : 0)) ? past : null;
    const wait = stops ? display ? watch.budget * 2 ** Math.min(4, stops - 1) : Infinity : again ? 2 * again.wait : display ? watch.budget : first;
    const tries = stops || !display ? 0 : again ? Math.max(0, again.tries - 1) : TRIES;
    if (!display) graph.live.state.changed?.add(step.id);
    return step[key] = { error: stopped(step, display && "face", stops ? Infinity : undefined), raw, timed, cache, wait, until: now + wait, tries, resume: !!display && stops === 1, moving: false, waiting: false };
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

  function keepLook({ id, media }: Step, { start, look, draft, clock }: Pick<Frame, "start" | "look" | "draft" | "clock">, fault: string | null = null, timed = false, stops = false) {
    if (!look) return;
    const effects = draft?.effects, past = media.looks?.[look.name], again = past?.wait && sameValue(past.basis[0], look.basis[0]) ? past : null;
    const tries = !stops ? 0 : again ? Math.max(0, again.tries - 1) : TRIES, waits = !!effects?.late || tries > 0;
    const { name, basis } = look, made = (tries ? past?.made : look.made) ?? null, at = clocks.wall(), took = at - start, cost = Math.min(took, past?.took ?? 0);
    if (past?.fault !== (tries ? null : fault) || past?.waits !== waits) graph.live.state.changed?.add(id);
    (media.looks ??= Object.create(null))[name] = { basis, made, fault: tries ? null : fault, at, took, cost, drawn: effects?.drawn, late: waits || !!effects?.passing, waits, moment: timed ? clock?.tick : undefined, tries, wait: !stops ? 0 : again ? 2 * again.wait : watch.budget };
  }

  const stationary = Symbol();
  function hold() {
    if (!graph.compiled?.shutter || !watch.node) return;
    if (watch.node.clock?.look !== undefined) throw stationary;
    watch.node.step.media.holds = true;
  }
  const outsideMemory = new WeakMap<object, boolean>();
  function retained(value: unknown): boolean {
    if (value === null || typeof value !== "object") return false;
    const known = outsideMemory.get(value);
    if (known !== undefined) return known;
    const found = ArrayBuffer.isView(value) || !!api.mediaIn(value, false) || !lists.isPacked(value) && Object.values(value).some(retained);
    if (Object.isFrozen(value)) outsideMemory.set(value, found);
    return found;
  }
  const random = Math.random;
  Math.random = () => {
    hold();
    return random();
  };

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
    hold();
    if (graph.compiled) act();
    else note(act);
  }

  const warned: (readonly [id: string | undefined, words: string])[] = [];
  const devices = { listens: false };
  function useDevice() {
    hold();
    note(() => { devices.listens = true; });
  }

  function place(): Spot | undefined {
    hold();
    const frame = watch.node;
    if (frame?.raw && frame.draft?.runner && !frame.step.def.background) return [frame.id, ...frame.draft.trail ?? []];
  }

  const { makeReaders, channel } = make.helper({ sharing, office, need, wall: clocks.wall, texture(width, height, data) {
    pictures.grow(data.byteLength);
    return resource({ texture: { format: "r8", width, height } }, data);
  } });
  function stamp(file: string) {
    const version = disk.stamp(file);
    (effectsOf(own("stamp")).files ??= new Map()).set(file, version);
    return version;
  }
  const reels = { stamp, fail, freezeTree, graphics, resolve, useDevice, note, need, wall: clocks.wall, place, makeReaders };
  const viewer = {
    name: "live", program: programs.live,
    missing: "PipeWire was not found on this computer",
    alone: "Gemma's program for cameras and screens, gemma-live, is missing",
  };
  const film = make.film({ ...reels, program: programs.film, first: () => !!watch.node?.draft?.ticking && !!watch.node.clock?.elapsed && !watch.node.clock.tick }), eyes = make.live({ ...reels, viewer });
  const sound = make.sound({ ...reels, name: fileName, channel, sharing, program: programs.save, exact: () => !!graph.compiled, ticking: () => !!watch.node?.draft?.ticking });
  function span(rate: number, shifted = false) {
    hold();
    clocks.note();
    return clocks.span(rate, undefined, shifted);
  }
  const savers = make.saver({ ...reels, changed: id => graph.live.state.changed?.add(id), channel, sharing, closing: api.closing, watch, passes: clocks.note, trace: error => trace(error), copy, printFormat: api.printFormat, isSound: api.isSound, span, warned, program: programs.save });

  function own(name: string, flag?: "saves" | "ahead" | "background") {
    const draft = watch.node?.draft?.runner ? watch.node.draft : fail(name, "only execute can use it");
    if (flag && !draft.runner?.def[flag]) fail(name, flag === "background" ? "only an async execute can use it" : `write ${flag} into the node to use it`);
    return draft;
  }
  const effectsOf = (draft: Draft): Effects => draft.effects ??= {};
  function follow(name: string) {
    const turn = watch.node?.draft?.turn;
    if (!turn || turn.names.has(name)) return;
    turn.names.add(name);
    turn.draft.runner?.media.reads.note(name);
    if (turn.heeds) turn.draft.using?.(turn);
  }
  function brought(name: string, input: string) {
    const { inputs, runner } = own(name);
    runner?.media.reads.note(input);
    follow(input);
    return inputs?.[input];
  }
  const namesOf = (groups: Table<{ readonly members: readonly string[] }>): Table<readonly string[]> => freezeTree(Object.fromEntries(Object.entries(groups).map(([key, { members }]) => [key, [...members]])));
  function recordPage(input: string) {
    const value = brought("recordPage", input);
    if (!lists.isPacked(value) || !value.far || value.layout.bare) return null;
    const layout = lists.send(value), { length, columns } = layout, fields = layout.fields as RecordFields;
    const project = (selected: RecordFields) => lists.load({ ...layout, fields: selected, columns: selected.map(field => columns[fields.indexOf(field)]) });
    type Reading = { source: object; start: number; fields: RecordFields; data: ReturnType<typeof lists.thin> };
    type Page = { at: number; pending?: Reading; source?: object; sample?: RecordSample };
    return {
      length, fields,
      field(name: string, component?: number) {
        const raw = lists.raw(value, name);
        if (!raw) return;
        const { data, width } = raw;
        if (component === undefined) return lists.plain(data, length);
        if (component < width) return lists.plain(lists.isFar(data) ? data.component(width, component) : data.filter((_, i) => i % width === component), length);
      },
      items(name?: string, at?: number) {
        const part = name === undefined ? value : project(fields.filter(([key]) => key === name));
        return lists.open(at === undefined ? part : lists.thin(part, [at])) as readonly unknown[];
      },
      read(start: number, count: number, selected: RecordFields) {
        const { card } = pictures, page: Page = (card.drawn.last as Page | undefined) ?? { at: -Infinity };
        card.drawn.last = page;
        const current = () => page.sample?.start === start && sameValue(selected, page.sample.fields) ? page.sample : null;
        if (!page.pending) {
          const sample = current();
          if (sample && page.source === value && sample.rows.length === count) return sample;
          if (!count || !selected.length) return null;
          if (clocks.wall() - page.at < 150) {
            card.goOn(true);
            return sample;
          }
          page.at = clocks.wall();
          const data = lists.thin(project(selected), Array.from({ length: count }, (_, i) => start + i));
          page.pending = { source: value, start, fields: selected, data };
        }
        const pending = page.pending;
        if (lists.isPacked(pending.data)) {
          const far = lists.far(pending.data);
          for (const column of far) column.order();
          if (far.some(column => !column.isRead) && card.goOn(true)) return current();
        }
        page.source = pending.source;
        page.sample = { start: pending.start, fields: pending.fields, rows: lists.open(pending.data) as readonly unknown[] };
        page.pending = undefined;
        const sample = current();
        if (page.source !== value || !sample || count !== sample.rows.length) card.goOn(true);
        return sample;
      },
    };
  }
  const tools: Record<string, (...given: never[]) => unknown> = {
    all() {
      clocks.available();
      const values = api.declaration();
      if (values) return [values, Object.freeze({ item: 0 })];
      const { all, draft } = watch.node ?? {};
      if (draft?.turn && draft.whole) {
        draft.turn.whole = true;
        if (draft.turn.heeds) draft.using?.(draft.turn);
      }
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
    forward(input: string) {
      if (watch.node?.draft) watch.node.draft.route = input;
      return brought("forward", input);
    },
    received(output: string, value: unknown) {
      return api.received(own("received").runner!.outputs[output], value, output);
    },
    column: (input: string, field: string, type?: string) => lists.open(lists.columnOf(brought("column", input), field, type)),
    raw: (input: string, field?: string) => lists.raw(brought("raw", input), field),
    series: (input: string) => lists.series(brought("series", input)),
    recordPage,
    indexed: (input: string) => lists.indexed(brought("indexed", input)),
    indices: lists.indices,
    mask: (input: string) => lists.mask(brought("mask", input)),
    diagram(value?: object) {
      if (!value) return watch.node?.cache?.diagram;
      own("diagram").diagram = value;
    },
    nodeId: () => watch.node?.id ?? "",
    cabled(output: string) {
      own("cabled");
      const { step } = watch.node!;
      step.media.tells = true;
      return step.cabled.includes(output);
    },
    sourceTitle(input: string) {
      const step = watch.node?.step, source = step?.entry.sources[input];
      const group = step?.entry.sourceGroups?.[input];
      if (group) return group;
      if (!step || !source) return;
      step.media.names = true;
      const from = graph.live.plan.get(source.node);
      return from?.entry.title ?? from?.entry.interface.labels.title ?? from?.def.title;
    },
    soundKey(input: string) {
      const source = watch.node?.step.entry.sources[input];
      return input + "." + JSON.stringify([source?.node, source?.port]);
    },
    soundSpan: (rate: number) => span(rate, true),
    soundFile: sound.open, openFilm: film.open,
    async vectorFile(bytes: Uint8Array, signal: AbortSignal) {
      const reader = Bun.spawn([programs.save, "vector-file"], { stdin: bytes, stdout: "pipe", stderr: "pipe", windowsHide: true, signal });
      const [code, data, error] = await Promise.all([reader.exited, new Response(reader.stdout).text(), new Response(reader.stderr).text()]);
      if (code) throw Error(error.trim() || "Could not read the SVG.");
      return JSON.parse(data);
    },
    elapsed: clocks.elapsed, timeline: clocks.timeline,
    deliver(batch: string, rows: readonly Results[]) {
      own("deliver").events = { batch, rows };
    },
    period: () => 1 / (watch.node?.clock?.hz ?? graph.live.hz),
    simulated: () => {
      const seconds = clocks.delta(), clock = watch.node?.clock;
      return !clock?.tick ? 0 : clock.elapsed?.tick === clock.tick ? Math.min(0.25, seconds) : seconds;
    },
    exporting: () => !!(graph.compiled || own("exporting").film),
    ticking: () => own("ticking").ticking !== false,
    soon() { own("soon").timed ||= 1; },
    saver: () => own("saver", "saves").saver,
    recorded: () => recording(watch.node?.id),
    record(make: () => unknown) { own("record", "ahead").recorded = make; },
    signal() {
      clocks.available();
      const draft = own("signal", "background"), turn = draft.turn!;
      if (!turn.heeds) {
        turn.heeds = true;
        draft.using?.(turn);
      }
      if (turn.changed && !turn.controller.signal.aborted) {
        draft.draining?.(true);
        turn.controller.abort();
      }
      return turn.controller.signal;
    },
    again: () => !!own("again", "background").again,
    response(every?: number) {
      const draft = own("response", "background");
      if (every !== undefined) draft.every = every;
      return draft.response ?? {};
    },
    warn(text: string) {
      if (typeof text !== "string" || !text.trim()) fail("warn", "expected a text");
      if (graph.compiled) warned.push([watch.node?.id, text]);
      else if (own("warn").film) own("warn").error = text;
    },
    report(value: Results) {
      const draft = own("report", "background");
      draft.told = { ...draft.told, ...snapshot(value, "report", true) as Results };
      draft.report?.(draft.told);
    },
    watchFile(path: string) {
      if (typeof path !== "string" || !path.trim()) fail("watchFile", "expected the path of a file or a folder");
      const files = effectsOf(own("watchFile", "background")).files ??= new Map(), file = resolve(path);
      if (!files.has(file)) {
        const stamp = disk.stamp(file);
        files.set(file, stamp);
        outside().saw(watch.node!.id, [[file, stamp]]);
      }
      return [file, files.get(file)];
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
  function handing({ def: { names, background }, wants, outputs, media }: Pick<Runner, "wants" | "outputs" | "media"> & { readonly def: Pick<Instance, "names" | "background"> }) {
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
      media.reads.note(name, true);
      if (background) follow(name);
      if (now !== before && !sameValue(now, before)) clocks.echo();
    }
    const note = (name: string) => {
      media.reads.note(name);
      if (background) follow(name);
    };
    const take = giving(taken), given = new Handed(note, take), open = giving(held);
    const recalled = new Recalled(outputs, (name, { memory, brought }, value) => {
      if (!media.remembers) media.reads.heard?.("");
      media.remembers = true;
      const draft = watch.node?.draft;
      if (value !== undefined && memory !== none && draft && !draft.outer) {
        draft.recalled = value;
        draft.retention = "mixed";
      }
      if (graph.compiled?.shutter && retained(recalled.find({ memory, brought }, name))) hold();
      if (Object.hasOwn(brought, name)) echo(name, bunch(memory.inputs)[name], brought);
    }, open, bunch);
    const past = { memory: none, brought: none.inputs };
    function last(memory: Memory | null, inputs: Results = none.inputs) {
      past.memory = memory ?? none;
      past.brought = grouped ? bunch(inputs) : inputs;
      return recalled.open(past);
    }
    return {
      echo,
      last,
      close() {
        given.close();
        recalled.close();
        past.memory = none;
        past.brought = none.inputs;
      },
      give(inputs: Results, previous: Memory | null) {
        const brought = grouped ? bunch(inputs, previous && bunch(previous.inputs)) : inputs;
        return given.open(brought);
      },
      row(inputs: Results) {
        const row = { ...bunch(inputs) };
        for (const [name, value] of Object.entries(row)) if (value !== null && typeof value === "object") row[name] = take(value, name);
        return row;
      },
    };
  }

  function runNode(runner: Runner, inputs: Results, previous: Memory | null = null, draft: Draft = {}): Results | Promise<Results> {
    const { def } = runner, hands = def.background ? handing(runner) : runner.hands;
    if (!draft.outer) {
      draft.runner = runner;
      draft.inputs = inputs;
    }
    runner.media.remembers ??= def.background && def.execute.length > 1;
    if (def.background && runner.media.remembers) runner.media.reads.heard?.("");
    if (watch.node) watch.node.draft = draft;
    if (def.saves) draft.saver = savers.here();
    const given = hands.give(inputs, previous), last = hands.last(previous, inputs);
    if (!draft.whole) draft.both = [given, last];
    if (def.background) return resume(runner, inputs, given, last, previous, draft, hands);
    let answer: unknown;
    try {
      answer = def.execute.call(def.receiver, given, last);
    } catch (error) {
      close(draft, hands);
      throw error;
    }
    return endRun(runner, answer, previous, draft, hands);
  }

  let turns: Owner[] = [], owner = 0;

  const expired = Symbol();
  async function untilClosed<T>(turn: Owner, call: () => Promise<T>) {
    const cut = new Promise<never>((_, reject) => {
      turn.expire = () => {
        turn.expired = true;
        reject(expired);
      };
    });
    try {
      return await Promise.race([call(), cut]);
    } finally {
      turn.expire = undefined;
    }
  }

  async function closeTurn(turn: Owner, draft: Draft) {
    const node = watch.node!, before = node.draft, asked = clocks.asked[0];
    node.draft = turn.draft;
    if (turn.clock) clocks.enter(turn.clock);
    draft.using?.(turn);
    draft.draining?.(true);
    try {
      if (turn.expired) return;
      await untilClosed(turn, () => outside().within(turn.draft, turn.draft.trail ?? [], async () => {
        turn.controller.abort();
        if (!turn.iterator) return;
        let result = await turn.iterator.return(undefined);
        while (!result.done) result = await turn.iterator.next();
      }));
    } catch (error) {
      if (error === expired) return;
      while (draft.outer) draft = draft.outer;
      (draft.cleanup ??= []).push(trace(error));
    } finally {
      turn.iterator = undefined;
      draft.draining?.(false);
      if (node.clock) clocks.enter(node.clock);
      clocks.asked[0] = asked;
      node.draft = before;
    }
  }

  async function arrange(draft: Draft, positions: readonly { place: number; inputs: Results; invalid?: boolean }[], changed?: () => boolean) {
    const retiring = new Set(turns.filter(turn => turn.iterator));
    turns = positions.map(({ place, inputs, invalid }, slot) => {
      const old = turns[place];
      if (!draft.again && !invalid && old?.iterator) {
        const { names } = old.draft.runner!.def;
        old.changed ||= !!old.whole && (slot !== place || changed?.()) ||
          old.names.values().some(name => (atKey(names, name) ?? [name]).some(key => !sameValue(inputs[key], old.inputs[key]))) ||
          old.files.entries().some(([file, stamp]) => !outside().fits(file, stamp));
        if (!old.heeds || !old.changed) {
          retiring.delete(old);
          return old;
        }
      }
      return { key: ++owner, controller: new AbortController(), repeat: old?.repeat, draft, inputs, names: new Set<string>(), files: new Map<string, string>(), paths: new Set<string>() };
    });
    for (const turn of retiring) await closeTurn(turn, draft);
  }

  async function endTurns(draft: Draft, close: boolean) {
    if (close) await arrange(draft, []);
    draft.open = turns.filter(turn => turn.iterator).map(turn => turn.key);
  }

  async function resume(runner: Runner, inputs: Results, given: Results, last: Results, previous: Memory | null, draft: Draft, hands: Runner["hands"]) {
    if (!draft.outer) {
      await items.single(draft, inputs);
      items.check(draft);
    }
    const turn = turns[draft.slot ?? 0];
    draft.turn = turn;
    draft.again ||= turn.repeat;
    turn.repeat = false;
    turn.held = previous;
    turn.inputs = inputs;
    turn.draft = draft;
    turn.clock = watch.node?.clock;
    draft.using?.(turn);
    if (turn.whole) runner.media.reads.all();
    else for (const name of turn.names) runner.media.reads.note(name);
    Object.assign(effectsOf(draft), { files: turn.files, paths: turn.paths });
    outside().saw(runner.id, turn.files, turn.paths);
    const { controller } = turn;
    const abort = () => controller.abort();
    draft.signal?.addEventListener("abort", abort);
    try {
      let value;
      if (runner.def.generator) {
        const iterator = turn.iterator ??= runner.def.execute.call(runner.def.receiver, given, last) as NonNullable<Owner["iterator"]>;
        const result = await clocks.sample(() => untilClosed(turn, () => iterator.next(given)));
        if (result.done) turn.iterator = undefined;
        else clocks.note();
        value = result.value;
      } else for (;;) {
        try {
          value = await clocks.sample(() => untilClosed(turn, async () => runner.def.execute.call(runner.def.receiver, given, last)));
          break;
        } catch (error) {
          if (!draft.waitLate || !isLate(error) || controller.signal.aborted) throw error;
          await draft.waitLate(troubleOf(error).message ?? "");
          if (controller.signal.aborted) break;
          turn.writeAt = 0;
        }
      }
      if (!controller.signal.aborted) return endRun(runner, value, previous, draft, hands);
    } catch (error) {
      if (!controller.signal.aborted) {
        await closeTurn(turn, draft);
        if (runner.def.generator && isLate(error)) {
          clocks.asked[0] = 0;
          throw new Retold(troubleOf(error).message || "The graphics card didn't finish in time.");
        }
        throw error;
      }
    } finally {
      draft.signal?.removeEventListener("abort", abort);
      if (!turn.iterator) close(draft, hands);
    }
    await closeTurn(turn, draft);
    draft.skipped = true;
    if (draft.outer) turn.repeat = draft.again;
    clocks.note();
    draft.state = turn.held?.state ?? null;
    return turn.held?.outputs ?? emptyOutputs(runner.outputs);
  }

  function lookWith(runner: Runner, show: Show, inputs: Results, memory: Memory) {
    const hands = handing({ ...runner, media: { ...runner.media, reads: new Reading([]), remembers: true } });
    const both = [hands.give(dictionary(inputs), memory), hands.last(memory)] as const;
    return { both, make: () => snapshot(show(...both) ?? null, "display", true) };
  }

  function endRun(runner: Runner, answer: unknown, previous: Memory | null, draft: Draft, hands: Runner["hands"]) {
    const { media, outputs } = runner;
    let given: unknown;
    try {
      given = answerOf(answer);
    } finally {
      if (!draft.turn) close(draft, hands);
    }
    const value = checkedOutputs(outputs, given, previous, draft, media);
    if (draft.retention) draft.recalled = undefined;
    if (draft.scope !== undefined && given) {
      let root = draft;
      while (root.outer) root = root.outer;
      for (const name in outputs) if (atKey(given as Results, name) !== undefined) (root.offered ??= new Set()).add(name);
    }
    const state = draft.state = remembered(runner, draft.told ? { ...draft.told, ...given as Results } : given, previous?.state as Results | null, draft);
    if (media.makes && previous) note(() => shorten(previous, state));
    draft.accept?.();
    if (draft.audio) for (const send of draft.audio.splice(0)) note(send);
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
      const kept = snapshot(value, name, media), was = atKey(old, name);
      if (kept === was) continue;
      grows ||= typeof was !== "number" || typeof kept !== "number";
      (state ??= dictionary(old))[name] = typeof kept === "object" && sameValue(kept, was) ? was : kept;
      media.stores = true;
    }
    const now = state && !draft.outer ? Object.freeze(state) : state ?? old;
    if (state && grows && watch.moment?.look === undefined) pictures.remember(id, now, old);
    if (!draft.outer) draft.error = (now?.error ?? undefined) as string | undefined;
    return now;
  }

  function localValues(raw: Results, locals: Config, wired: ReadonlySet<string>) {
    const values = dictionary(raw);
    for (const [key, value] of Object.entries(locals)) {
      if (!wired.has(key)) values[key] = value;
    }
    return values;
  }

  function resolveValues(step: Step, raw: readonly unknown[], old?: Sample, refused?: unknown[]): Results {
    const values = dictionary(step.fixed), before = old?.refused || !old?.raw ? undefined : old.now ?? old.raw;
    for (let i = 0; i < raw.length; i++) {
      const [name, from] = step.wires[i], turn = step.turns[name];
      if (before && old?.inputs && !from.late && raw[i] === before[i] && !step.parts.has(name)) {
        values[name] = old.inputs[name];
        continue;
      }
      let value = turn ? lists.turn(turn, raw[i]) : raw[i];
      if (value !== null && step.single.has(name)) value = lists.sole(value);
      value = limited(step.limits[name], value);
      if (step.parts.has(name)) values[name] = step.spread[0].includes(name) ? items.mend(step, name, value, refused, items.admitList) : value;
      else values[name] = typeof value !== "object" && !step.unsure.has(name) ? value : items.mend(step, name, value, refused);
    }
    return values;
  }

  let serial = 0;
  function buildPlan(order: readonly string[], changed: readonly Entry[], previous?: { readonly plan: Plan }, heard?: (setting: string) => void) {
    const entries = new Map(changed.map(entry => [entry.id, entry]));
    const plan: Plan = new Map(), cables = Map.groupBy(order.flatMap(id => Object.values((entries.get(id) ?? previous?.plan.get(id)?.entry)?.sources ?? {})), ({ node }) => node);
    for (const id of order) {
      const old = previous?.plan.get(id), cabled = [...new Set(cables.get(id)?.map(({ port }) => port))].sort();
      const renamed = old?.media.names && old.wires.some(([, { node }]) => entries.has(node));
      const entry = entries.get(id) ?? (renamed || old?.media.tells && !sameValue(old.cabled, cabled) ? { ...old.entry, signature: undefined } : undefined);
      if (!entry) {
        plan.set(id, old ?? fail(id, "missing plan entry"));
        continue;
      }
      const { kind, sources, actual: shapes, typed, held = [], unsure = [], single = [], turns = {}, spread = [], doors = [], ring = false, interface: spec } = entry;
      const { config, groups, labels, words, refused, locals: own = {}, ...ports } = spec, connected = Object.freeze(Object.keys(sources)), inputs = mapRecord(spec.inputs, "inputs", common), outputs = mapRecord(spec.outputs, "outputs", common);
      const known = definitions.get(kind) ?? fail(kind, "unknown node kind");
      const { slots: declares, values, facts: { types, def: { names } } } = entry.portError !== undefined
        ? { slots: {}, values: {}, facts: { types: {}, def: { names: {} } } }
        : declared(known, config, [...connected, ...Object.keys(inputs)], typed);
      const def: Instance = entry.portError !== undefined
        ? { ...known, names, connected, background: false, generator: false, whole: undefined, saves: false, display: null, execute() { throw entry.portError; } }
        : { ...known, names, connected };
      const bindings = Object.keys(inputs).map((name): readonly [string, Source | null] => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      freezeTree([shapes, config]);
      const slots = mapRecord(declares, "inputs", slot => ({ ...slot, kind: common(slot.kind) }));
      const limits = Object.fromEntries(connected.map(name => [name, common(spread.filter(ports => ports.includes(name)).reduce<Kind>(kind => array(kind), slots[name].kind))]));
      const settings: Config = Object.freeze(Object.fromEntries(Object.entries(values).filter(([name]) => !Object.hasOwn(inputs, name) || spec.stray?.includes(name))));
      const structure = JSON.stringify([kind, entry.owner, sources, held, ring, ports, Object.keys(settings), Object.keys(groups), def.open && Object.values(slots).map(({ kind }) => kind), shapes, typed, spread, single, turns, old?.media.tells && cabled]);
      const alike = old?.structure === structure && old.def.execute === def.execute ? old : undefined, reusable = alike && (alike.timeout ? sameValue(alike.values, values) : alike.media.reads.fits(alike.values, values)) ? alike : undefined;
      const members = new Set(Object.values(names).flat());
      const media: Step["media"] = reusable?.media ?? {
        reads: alike?.media.reads ?? new Reading([...Object.keys(settings), ...Object.keys(inputs).filter(name => !members.has(name)), ...Object.keys(names)], heard),
        remembers: alike?.media.remembers, stores: alike?.media.stores, tells: old?.media.tells, last: null, looks: def.execute === old?.def.execute ? old?.media.looks : undefined,
      };
      const runner: Runner = { id, def, slots, wants: inputs, outputs, media, hands: handing({ def, wants: inputs, outputs, media }) };
      const all = Object.keys(outputs);
      function run(values: Results, previous: Memory | null, draft: Draft) {
        if (def.background) return runNode(runner, values, previous, draft);
        const start = probe.on ? probe.now() : 0;
        let result: Results;
        try {
          result = runNode(runner, values, previous, draft) as Results;
        } finally {
          if (start) probe.add("execute", id, start);
        }
        for (const port of media.remembers ? all : held) pictures.hold(draft.columns ? draft.columns[port]?.[draft.at!] : result[port]);
        return result;
      }

      const calm = !def.background && !def.saves;
      const signature = entry.signature ?? reusable?.signature ?? String(++serial), same = !!reusable && sameValue(reusable.config, config);
      const free = (name: string, value: unknown = null) => value === null && slots[name].free ? undefined : value, shown = ([name]: readonly [string, unknown]) => ![...spec.unused ?? [], ...spec.stray ?? []].includes(name);
      const locals = Object.freeze(Object.fromEntries(Object.entries(own).filter(shown).map(([name, value]) => [name, free(name, snapshot(value, name, true))])));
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
        cabled,
        parts: new Set(spread.flat()),
        unsure: new Set(unsure),
        single: new Set(single),
        turns: Object.assign(Object.create(null), turns),
        seen: Object.create(null),
        run,
        structure,
        signature,
        sink: Object.keys(outputs).length === 0 || def.saves,
        layout: same && !renamed && sameValue(reusable.entry.sourceGroups, entry.sourceGroups) && sameValue(reusable.doors, doors) ? reusable.layout : undefined,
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
        shapes,
        outputs,
        entry: { ...entry, signature },
      };
      if (step.displayTimeout && !same) Object.assign(step, { displayTimeout: undefined, past: { timeout: step.past?.timeout } });
      if (spread.length) step.run = items.spread(step, step.run);
      plan.set(id, step);
    }
    let index = 0;
    for (const step of plan.values()) step.index = index++;
    return plan;
  }

  const isLate = (error: unknown) => troubleOf(error).passing === "late";
  function excuse(draft: Pick<Effects, "late" | "passing">, error: unknown, clock: Clock | null | undefined) {
    if (error instanceof Retold && error.failed && error.by !== watch.node?.id && !watch.node?.look) return;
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
  const items = make.items({ arrange, probe, proofs, weaver, lists, sameValue, emptyOutputs, freezeTree, troubleOf, excuse, admit, Handed, pictures, outside, clocks, bundler, now: () => watch.moment ?? null });

  function evaluate(step: Step, raw: readonly unknown[], old: Sample | undefined, clock: Clock, strict: boolean, state: Ticking, ordered = false): Sample | (() => Sample | undefined) {
    const required = strict && (graph.compiled?.required?.has(step.id) ?? true);
    const refused: unknown[] = [], inputs = resolveValues(step, raw, old, refused), empty = () => emptyOutputs(step.outputs);
    const previous = old?.previous ?? null, spread = step.spread.length > 0, { tick } = clock;
    const notes: (() => void)[] = [], draft: Draft = { notes, required, ordered, film: strict ? clock : null, state: previous?.state ?? null, effects: old?.drawn === undefined ? undefined : { drawn: old.drawn }, ticking: state.ticking, plan: state.plan, scope: state.scope };
    if (old?.reconnected) draft.reconnected = old.reconnected;
    if (state.play?.id === step.id) {
      draft.fresh = true;
      draft.play = state.play.value;
    }
    if (old?.curve && (!spread || old.curve.picks === items.picks)) draft.curve = { ...old.curve };
    let timeout: Timeout | undefined;
    if (step.timeout) {
      if (mustWait(step, raw, old, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    if (!refused.length && !timeout && step.def.background) {
      try {
        const answer = wait(step, inputs, clock, draft, previous);
        return () => finish(answer);
      } catch (error) {
        refused.push(error instanceof Retold && error.failed ? new Retold(error.message) : error);
      }
    }
    return finish()!;

    function finish(answer?: () => Results | undefined): Sample | undefined {
      const { media } = step, { reads, last: before } = media, frame = media.last = enter(step, raw, { clock, draft }), runs = !refused.length && !timeout;
      let whole = true;
      if (runs && !draft.resume) reads.begin();
      clocks.enter(clock);
      try {
        if (refused.length) throw refused[0];
        if (timeout) throw new Retold(timeout.error);
        const result = answer ? answer() : draft.resume ? draft.resume() : step.run(inputs, previous, draft) as Results;
        if (!result) {
          whole = false;
          media.last = before;
          return;
        }
        const value = Object.freeze(kept(result, old?.value));
        if (required && draft.dependency) throw new Retold(draft.dependency.message, draft.dependency.by);
        if (required && draft.fault) throw new Retold(draft.fault);
        const warning = draft.fault ?? draft.error;
        if (strict && warning && warning !== old?.error) notes.push(() => { warned.push([step.id, warning]); });
        if (step.def.saves && !draft.idle) notes.push(() => savers.ran(step.id, frame.start));
        if (draft.audio) notes.push(...draft.audio);
        if (clock.look === undefined) {
          const trouble = carry(notes.splice(0));
          if (trouble) throw trouble.error;
          outside().saw(step.id, draft.effects?.files, draft.effects?.paths);
        }
        [media.proofs, media.checked] = [frame.proofs, undefined];
        const { passing: reported, drawn } = draft.effects ?? {};
        const passing = reported ?? (old?.passing && old.passing.until > tick ? old.passing : undefined);
        const taken = spread && draft.inputs || inputs;
        const sample: { -readonly [K in keyof Sample]: Sample[K] } = {
          raw, inputs: taken, value, offered: draft.offered, fault: draft.fault, files: draft.effects?.files, report: draft.reported, error: draft.fault ?? passing?.error ?? draft.error, passing, curve: draft.curve,
          events: draft.events, ordered: draft.ordered, route: draft.route, retention: draft.retention, diagram: draft.diagram, place: draft.place,
          tick, timed: Math.max(clocks.leave(), draft.timed ?? 0), recorded: draft.recorded, drawn,
          previous: { inputs: taken, outputs: value, state: draft.state ?? null },
        };
        if (!strict) sample.error = pictures.failedIn(value, step.id)?.message ?? sample.error;
        return sample;
      } catch (error) {
        const timed = clocks.leave();
        if (clock.look !== undefined) {
          if (error === stationary) return;
          throw strictly(step, error);
        }
        if (isLate(error)) {
          if (draft.resume && (state.exact || film.loading() || sound.loading())) {
            state.resume = finish;
            carry(notes.splice(0));
          }
          whole = false;
          media.last = before;
          if (frame.proofs && !(media.checked && frame.proofs.isSubsetOf(media.checked))) media.checked = frame.proofs;
          throw error;
        }
        if (!troubleOf(error).passing) outside().lost([], trace(error));
        carry(notes);
        outside().saw(step.id, draft.effects?.files, draft.effects?.paths);
        if (required) throw strictly(step, draft.dependency ? new Retold(draft.dependency.message, draft.dependency.by) : error);
        const text = excuse(effectsOf(draft), error, clock);
        if (strict && text && text !== old?.error) warned.push([step.id, text]);
        return { raw, inputs, tick, fault: text, place: troubleOf(error).place ?? draft.place, files: draft.effects?.files, report: draft.reported, timed: timeout ? timeout.timed : Math.max(timed, draft.timed ?? 0), value: empty(), refused: refused.length > 0, error: timeout?.error ?? text, timeout, passing: draft.effects?.passing, drawn: old?.drawn,
          previous: troubleOf(error).passing === "gone" ? null : spread && previous?.state ? { ...previous, state: { ...previous.state, by: null } } : previous };
      } finally {
        reads.end(whole);
        frame.draft = undefined;
        leave(null);
      }
    }
  }

  return {
    TRIES, hold, note, stuckAt, enter, leave, each, disable, retry, warned, devices, sound, reels, viewer, film, eyes, savers, namesOf, handing, lookWith, stopped, endTurns, runNode, localValues, tools,
    resolveValues, buildPlan, excuse, evaluate, items, keepLook,
  };
};
