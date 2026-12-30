import { array, fileName, type RecordFields, type RecordSample } from "../libraries/core/internal.ts";
import type { Kind, Table } from "../libraries/core/index.ts";
import type { Clock, Config, Draft, Effects, Entry, Fail, Fault, Frame, Instance, Kinds, List, Media, Memory, Plan, Results, Runner, Sample, Shared, Source, Spot, Step, Timeout, Owner, Values, Wire } from "./types.ts";

interface Ticking { readonly play?: { readonly id: string; readonly value: number }; readonly scope?: string; readonly exact?: boolean; readonly plan?: Plan; readonly edited?: boolean; readonly ticking?: boolean }

export default (api: Shared & Values & Kinds & Media) => {
  "use strict";
  const {
    weaver, programs, office, lists, watch, probe, clocks, sharing, graphics, Retold, seconds, troubleOf, tookTooLong, resolve, disk, denied = {}, make, graph, outside, wait, definitions, installed,
    atKey, sameValues, copy, resource, trace, strictly, emptyOutputs, mapRecord, snapshot, common, limited, Reading, hand,
    longPorts, answerOf, checkedOutputs, admit, spreadValues, kept, pictures, sameValue, bundler, recording = () => null,
  } = api, fail: Fail = api.fail;
  const { freezeTree, dictionary } = lists, TRIES = 2;
  let now = 0;
  function enter(step: Step, raw: readonly unknown[] | undefined, { clock, data, display = false, cache, draft, rows }: Partial<Pick<Frame, "clock" | "data" | "display" | "cache" | "draft" | "rows">>) {
    const frame: Frame = { waiting: !!draft?.errand || watch.node?.waiting, step, id: step.id, raw, clock, data, display, shut: display, cache, draft, rows, start: now || clocks.wall(), inner: 0, rested: watch.node?.rested ?? watch.rested };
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
    const timeout = disable(step, { ...frame, timed });
    data?.expire(timeout.error);
  }

  function stopped({ def: { title } }: Step, part?: string | false, limit = watch.budget) {
    const whose = part ? title ? `The ${part} of ${title}` : `This ${part}` : title ?? "This node";
    const what = limit === Infinity ? "took longer than allowed, so Gemma had to restart its engine" : `took longer than ${seconds(limit)} and was stopped`;
    return `${whose} ${what}. It ${part ? "is drawn" : "runs"} again when an input or an argument changes.`;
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

  const stationary = Symbol();
  function hold() {
    if (!graph.compiled?.shutter || !watch.node) return;
    if (watch.node.clock?.look !== undefined) throw stationary;
    watch.node.step.media.holds = true;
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

  function place(index?: number): Spot | undefined {
    hold();
    const frame = watch.node;
    if (!frame?.raw || !frame.draft?.runner || frame.step.def.background) return;
    const { draft, step, id } = frame;
    if (index === undefined) return [id, ...draft.trail ?? []];
    if (draft.keys === undefined && draft.inputs) draft.keys = items.keys(step, draft.inputs);
    return [id, draft.keys?.[index] ?? index];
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
    const column = inputs?.[input];
    const value = runner?.records && watch.node?.step.parts.has(input) && (column as List | null)?.length === 1 ? lists.at(column, 0) : column;
    return lists.isTable(value) ? lists.tableOf(value) : value;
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
      return watch.node?.rows?.() ?? fail("all", "only display can use it. execute receives all inputs");
    },
    plot() {
      const draft = watch.node?.draft;
      if (draft && !graph.compiled) return draft.curve ??= { picks: items.picks };
    },
    forward(input: string) {
      if (watch.node?.draft) watch.node.draft.route = input;
      return brought("forward", input);
    },
    received(output: string, value: unknown) {
      const { outputs } = own("received").runner!, spec = outputs[output];
      return api.received(spec.items!, value, output);
    },
    column: (input: string, field: string, type?: string) => lists.open(lists.columnOf(brought("column", input), field, type)),
    raw: (input: string, field?: string) => lists.raw(brought("raw", input), field),
    mapColumn(given: readonly Results[], input: string | readonly string[], map: (shared: Results) => Results | null) {
      const batch = batches.get(given);
      if (!batch || !batch.names.every(name => typeof input === "string" ? name === input : input.includes(name))) return;
      const made = map(batch.shared());
      if (!made) return;
      const columns = dictionary(), count = given.length;
      for (const [name, value] of Object.entries(made)) {
        if (Array.isArray(value) && value.length === count) columns[name] = lists.gather(value);
        else if (lists.isFar(value) || value instanceof Float64Array) {
          if (lists.isFar(value)) pictures.enlist(value.desk);
          columns[name] = lists.plain(value, count);
        } else return fail(name, "expected a column");
      }
      const rows = deferred(count, () => Array.from({ length: count }, (_, i) =>
        Object.freeze(Object.fromEntries(Object.keys(columns).map(name => [name, lists.at(columns[name], i)])))));
      answers.set(rows, columns);
      return rows;
    },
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
    saver: (index?: number) => {
      const draft = own("saver", "saves");
      return index === undefined ? draft.saver : savers.here(index);
    },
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
      if (watch.node?.step.def.local) {
        const draft = own("warn");
        draft.error = draft.error ? draft.error + "\n" + text : text;
      } else if (graph.compiled) warned.push([watch.node?.id, text]);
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

  const immutable: ProxyHandler<readonly Results[]> = {
    set: () => false, defineProperty: () => false, deleteProperty: () => false, setPrototypeOf: () => false,
    get(rows, name, list) {
      if (name === "map") return (f: (row: Results, i: number, list: readonly Results[]) => unknown, self?: unknown) =>
        rows.map((row, i) => f.call(self, row, i, list));
      return Reflect.get(rows, name, list);
    },
  };

  const batches = new WeakMap<readonly Results[], { names: string[]; shared(): Results }>();
  const answers = new WeakMap<readonly Results[], Results>();
  function deferred(count: number, make: () => readonly Results[]) {
    let rows: readonly Results[] | undefined;
    const read = () => rows ??= make();
    return new Proxy<readonly Results[]>(new Array(count), {
      ...immutable, preventExtensions: () => false,
      get: (_, name, list) => name === "length" ? count : immutable.get!(read(), name, list),
      has: (_, name) => Reflect.has(read(), name),
      ownKeys: () => Reflect.ownKeys(read()),
      getOwnPropertyDescriptor: (_, name) => Reflect.getOwnPropertyDescriptor(read(), name),
    });
  }

  function handing({ def: { names, background, signature }, wants, media }: Pick<Runner, "wants" | "outputs" | "media"> & { readonly def: Pick<Instance, "names" | "background" | "signature"> }) {
    const bundle = bundler(names, wants, signature.inputs), grouped = Object.keys(names).length > 0;
    const long = longPorts(wants), members = new Set(Object.values(names).flat());
    const taken = new Map(long.filter(name => !members.has(name)).map(name => [name, wants[name]]));
    const take = (value: object, name: string) => {
      if (Object.hasOwn(names, name)) return value;
      const spec = taken.get(name);
      return spec ? hand(spec, value) : lists.open(value);
    };
    const note = (name: string) => {
      media.reads.note(name);
      if (background) follow(name);
    };
    const access: ProxyHandler<Results> = {
      get(row, name) {
        clocks.available();
        if (typeof name === "string" && watch.node?.draft?.runner?.media === media) note(name);
        return Reflect.get(row, name);
      },
      ownKeys(row) {
        clocks.available();
        const names = Object.keys(row);
        if (watch.node?.draft?.runner?.media === media) for (const name of names) note(name);
        return names;
      },
    };
    return {
      note,
      row(inputs: Results) {
        const row = { ...grouped ? bundle(inputs) : inputs };
        for (const [name, value] of Object.entries(row)) if (value !== null && typeof value === "object") {
          if (lists.isPacked(value) || lists.isTable(value)) Object.defineProperty(row, name, { get: () => take(value, name) });
          else row[name] = take(value, name);
        }
        return row;
      },
      batch(rows: readonly Results[]) {
        if (rows.length <= 32) return Object.freeze(rows.map(row => new Proxy(Object.freeze(this.row(row)), access)));
        media.reads.all();
        if (!grouped && !taken.size) {
          for (let i = 0; i < rows.length; i++) Object.freeze(rows[i]);
          return new Proxy(rows, immutable);
        }
        const result = new Array<Results>(rows.length);
        for (let i = 0; i < rows.length; i++) {
          const row = grouped ? bundle(rows[i]) : rows[i];
          let copied: Record<string, unknown> | undefined;
          for (const name in row) {
            const value = row[name];
            if (!value || typeof value !== "object") continue;
            const opened = take(value, name);
            if (opened !== value) (copied ??= { ...row })[name] = opened;
          }
          result[i] = Object.freeze(copied ?? row);
        }
        return new Proxy(result, immutable);
      },
    };
  }

  function batchOf(runner: Runner, inputs: Results, hands: Runner["hands"], draft: Draft) {
    if (!runner.records) return hands.batch([inputs]);
    const make = () => hands.batch(runner.records!(inputs, draft)), step = watch.node?.step;
    if (runner.def.background || step?.runner !== runner || step.late.size) return make();
    const ports = step.spread[0], many = ports.filter(name => (inputs[name] as { length: number } | null)?.length !== 1);
    if (!many.length || ports.some(name => step.unsure.has(name))) return make();
    const list = inputs[many[0]];
    if (!lists.isPacked(list) || list.length < lists.SHARED || list.holed) return make();
    for (const key of many) {
      const column = inputs[key];
      if (!lists.isPacked(column) || column.length !== list.length || column.holed) return make();
    }
    runner.media.reads.all();
    const rows = deferred(list.length, make);
    batches.set(rows, { names: many.map(name => step.asked[name]), shared() {
      const rest = { ...inputs };
      for (const key of ports) rest[key] = many.includes(key) ? null : lists.at(inputs[key], 0);
      return Object.freeze(hands.row(rest));
    } });
    return rows;
  }

  function runNode(runner: Runner, inputs: Results, previous: Memory | null = null, draft: Draft = {}): Results | Promise<Results> {
    const { def } = runner, hands = def.background ? handing(runner) : runner.hands;
    draft.runner = runner;
    draft.inputs = inputs;
    if (def.background && runner.media.remembers) runner.media.reads.heard?.("");
    if (watch.node) watch.node.draft = draft;
    const local = def.local;
    if (!local) throw def.error;
    const records = batchOf(runner, inputs, hands, draft);
    const execute = () => {
      local.revision++;
      return local.execute ? local.execute(records) : [];
    };
    if (def.background) return resume(runner, inputs, records, previous, draft, execute);
    return endRun(runner, execute(), draft);
  }

  let owner = 0;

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
      (draft.cleanup ??= []).push(trace(error));
    } finally {
      turn.iterator = undefined;
      draft.draining?.(false);
      if (node.clock) clocks.enter(node.clock);
      clocks.asked[0] = asked;
      node.draft = before;
    }
  }

  async function endTurn(draft: Draft) {
    const local = draft.runner?.def.local;
    if (!local?.turn) return;
    const turn = local.turn;
    local.turn = undefined;
    if (turn.iterator) await closeTurn(turn, draft);
  }

  async function resume(runner: Runner, inputs: Results, given: readonly Results[], previous: Memory | null, draft: Draft, execute: () => unknown) {
    const local = runner.def.local!;
    let turn = local.turn;
    if (turn?.iterator && !draft.again) {
      const { names } = runner.def, old = turn;
      turn.changed ||= turn.names.values().some(name => (atKey(names, name) ?? [name]).some(key => !sameValue(inputs[key], old.inputs[key]))) ||
        turn.files.entries().some(([file, stamp]) => !outside().fits(file, stamp));
    }
    if (!turn?.iterator || draft.again || turn.heeds && turn.changed) {
      await endTurn(draft);
      const fault = draft.required && (draft.fault ?? draft.cleanup?.splice(0).join("\n"));
      if (fault) throw fault;
      turn = local.turn = { key: ++owner, controller: new AbortController(), draft, inputs, names: new Set<string>(), files: new Map<string, string>(), paths: new Set<string>() };
    }
    draft.turn = turn;
    for (const name of runner.media.reads.read) turn.names.add(name);
    turn.inputs = inputs;
    turn.draft = draft;
    turn.clock = watch.node?.clock;
    draft.using?.(turn);
    for (const name of turn.names) runner.media.reads.note(name);
    Object.assign(effectsOf(draft), { files: turn.files, paths: turn.paths });
    outside().saw(runner.id, turn.files, turn.paths);
    const { controller } = turn;
    const abort = () => controller.abort();
    draft.signal?.addEventListener("abort", abort);
    try {
      let value;
      if (runner.def.generator) {
        if (turn.iterator) local.revision++;
        const iterator = turn.iterator ??= execute() as NonNullable<Owner["iterator"]>;
        const result = await clocks.sample(() => untilClosed(turn, () => iterator.next(given)));
        if (result.done) turn.iterator = undefined;
        else clocks.note();
        value = result.value;
      } else for (;;) {
        try {
          value = await clocks.sample(() => untilClosed(turn, async () => execute()));
          break;
        } catch (error) {
          if (!draft.waitLate || !isLate(error) || controller.signal.aborted) throw error;
          await draft.waitLate(troubleOf(error).message ?? "");
          if (controller.signal.aborted) break;
          turn.writeAt = 0;
        }
      }
      if (!controller.signal.aborted) return endRun(runner, value, draft);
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
      if (!turn.iterator && local.turn === turn) local.turn = undefined;
    }
    await closeTurn(turn, draft);
    draft.skipped = true;
    clocks.note();
    return previous?.outputs ?? emptyOutputs(runner.outputs);
  }

  function columnsOf(outputs: Table<Kind>, answer: unknown) {
    if (!Array.isArray(answer)) return fail("execute", "expected a list of output records");
    const ready = answers.get(answer);
    if (ready) return ready;
    const names = Object.keys(outputs);
    if (answer.length >= lists.SHARED && names.length && names.every(name => outputs[name].items && outputs[name].items!.type !== "array")) {
      const writers = names.map(name => lists.writer(outputs[name].items!, answer.length, false));
      if (writers.every(Boolean)) {
        let i = 0;
        reading: for (; i < answer.length; i++) {
          const row = answer[i];
          if (!row || typeof row !== "object" || Array.isArray(row)) break;
          for (const name in row) if (!Object.hasOwn(outputs, name)) break reading;
          for (let k = 0; k < names.length; k++) {
            const name = names[k];
            if (!Object.hasOwn(row, name) || !writers[k]!.put(i, row[name])) break reading;
          }
        }
        if (i === answer.length) return Object.fromEntries(names.map((name, k) => [name, writers[k]!.done()]));
      }
    }
    const columns = Object.fromEntries(names.map(key => [key, new Array<unknown>(answer.length)]));
    for (let i = 0; i < answer.length; i++) {
      const value = answer[i];
      if (!value || typeof value !== "object" || Array.isArray(value)) return fail("execute[" + i + "]", "expected an output record");
      let row: Results = value;
      for (const key in value) {
        if (!Object.hasOwn(outputs, key)) fail("execute[" + i + "]." + key, "undeclared output");
        if (row === value && value[key] && typeof value[key] === "object") row = answerOf(value) as Results;
      }
      for (const key of names) {
        if (!Object.hasOwn(row, key) || row[key] === undefined) fail("execute[" + i + "]." + key, "missing output. Use null for a gap");
        columns[key][i] = row[key];
      }
    }
    return columns;
  }

  const fullOutputs = new WeakMap<Results, Results>();

  function endRun(runner: Runner, answer: unknown, draft: Draft) {
    const { outputs, def: { outlets, local } } = runner;
    let value: Results;
    if (outlets && Array.isArray(answer)) {
      const kinds = { ...outputs }, lengths: Record<string, number> = {};
      const groups = Object.entries(outlets).map(([key, { members, shape }]) => {
        let length = 0;
        for (const [i, row] of answer.entries()) {
          const values = row?.[key];
          if (values === undefined) fail("execute[" + i + "]." + key, "missing output");
          if (values != null && !Array.isArray(values)) fail("execute[" + i + "]." + key, "expected a list");
          length = Math.max(length, values?.length ?? 0);
        }
        if (length > 1000) fail(key, "too many sockets");
        lengths[key] = length;
        const names = [...members];
        while (names.length < length) {
          const name = key + names.length;
          names.push(name);
          kinds[name] = array(shape);
        }
        return { key, names };
      });
      const rows = answer.map(row => {
        const columns = { ...row };
        for (const { key, names } of groups) {
          delete columns[key];
          names.forEach((name, index) => { columns[name] = row[key]?.[index] ?? null; });
        }
        return columns;
      });
      const full = checkedOutputs(kinds, columnsOf(kinds, rows));
      value = Object.fromEntries(Object.keys(outputs).map(key => [key, full[key]]));
      fullOutputs.set(value, full);
      if (local) local.lengths = lengths;
    } else value = checkedOutputs(outputs, columnsOf(outputs, answer));
    if (runner.def.local && remembers(runner)) pictures.retain(runner.def.local.node);
    if (draft.scope !== undefined) for (const name in outputs) (draft.offered ??= new Set()).add(name);
    draft.accept?.();
    if (draft.audio) for (const send of draft.audio.splice(0)) note(send);
    return value;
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
      if (before && old?.inputs && !from.late && raw[i] === before[i] && !step.parts.has(name) && !(old.error && step.unsure.has(name))) {
        values[name] = old.inputs[name];
        continue;
      }
      const depth = step.expand?.[name];
      let value = raw[i];
      if (typeof depth === "object") value = spreadValues(depth, value);
      else {
        if (turn) value = lists.turn(turn, value);
        if (depth) for (let n = depth; n > 0; n--) value = lists.expand(value);
        if (step.entry.mixed?.includes(name) && (Array.isArray(value) || lists.isPacked(value)) && value.length === 1) value = lists.at(value, 0);
        if (value !== null && step.single.has(name)) {
          const whole = !step.parts.has(name) || admit(step, name, value, true) !== null;
          if (whole) value = lists.sole(value);
        }
      }
      value = limited(step.limits[name], value);
      if (step.parts.has(name)) values[name] = step.spread[0].includes(name) ? items.mend(step, name, value, refused, items.admitList) : value;
      else values[name] = typeof value !== "object" && !step.unsure.has(name) ? value : items.mend(step, name, value, refused);
    }
    return values;
  }

  let serial = 0;
  function buildPlan(order: readonly string[], changed: readonly Entry[], previous?: { readonly plan: Plan }, heard?: (name: string) => void) {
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
      const { kind, sources, actual: shapes, typed, held = [], unsure = [], single = [], turns = {}, spread: levels = [], doors = [], interface: spec } = entry;
      const { config: saved, groups, labels, words, refused, args: overrides, values: edited, locals: preset = {}, ...ports } = spec, connected = Object.freeze(Object.keys(sources)), inputs = mapRecord(spec.inputs, "inputs", common), outputs = mapRecord(spec.outputs, "outputs", common);
      const known = definitions.get(kind) ?? fail(kind, "unknown node kind");
      const prior = old?.def.create === known.create && old.entry.owner === entry.owner ? old.def.local ?? old.dormant : undefined;
      const now = entry.portError !== undefined
        ? { slots: {}, values: {}, config: saved, locals: preset, facts: { types: {}, def: { names: {} } }, local: undefined, error: entry.portError }
        : installed(entry, known, prior);
      const { slots: declares, values, facts: { types, def: { names } }, local, error, config, locals: own } = now;
      const def: Instance = !local
        ? { ...known, names, connected, background: false, generator: false, saves: false, error }
        : { ...known, ...local.mode, names, connected, local, outlets: spec.outputGroups };
      const bindings = Object.keys(inputs).map((name): readonly [string, Source | null] => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      freezeTree([shapes, config]);
      const slots = mapRecord(declares, "inputs", slot => ({ ...slot, kind: common(slot.kind) }));
      const depths = levels.length > 1 ? dictionary<number>() : undefined;
      if (depths) for (const name of levels.flat()) depths[name] = (depths[name] ?? -1) + 1;
      const spread = depths ? [Object.keys(depths)] : levels;
      let expand: Record<string, number | Kind> | undefined = depths;
      if (entry.varying) for (const [name, kind] of Object.entries(entry.varying)) {
        (expand ??= dictionary())[name] = kind.items || kind.union ? common(kind) : kind;
      }
      const limits = Object.fromEntries(connected.map(name => {
        const kind = api.cableLimits(slots[name].port ?? slots[name].kind, typed[name]);
        return [name, common(spread[0]?.includes(name) ? array(kind) : kind)];
      }));
      const args: Config = Object.freeze(Object.fromEntries(Object.entries(values).filter(([name]) => Object.hasOwn(known.args, name))));
      const structure = JSON.stringify([kind, entry.owner, entry.portError, sources, held, ports, Object.keys(args), Object.keys(groups), Object.values(slots).map(({ kind }) => kind), shapes, typed, levels, entry.varying, single, turns, old?.media.tells && cabled]);
      const alike = old?.structure === structure && old.def.create === def.create && old.def.local === local ? old : undefined, reusable = alike && (alike.timeout ? sameValue(alike.values, values) : alike.media.reads.fits(alike.values, values)) ? alike : undefined;
      const members = new Set(Object.values(names).flat());
      const media: Step["media"] = reusable?.media ?? {
        reads: alike?.media.reads ?? new Reading([...Object.keys(args), ...Object.keys(inputs).filter(name => !members.has(name)), ...Object.keys(names)], heard),
        remembers: alike?.media.remembers, tells: old?.media.tells, last: null,
      };
      const runner: Runner = { id, def, config, slots, wants: inputs, outputs, media, hands: handing({ def, wants: inputs, outputs, media }) };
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
        for (const port of media.remembers ? all : held) pictures.hold(result[port]);
        return result;
      }

      const calm = !def.background && !def.saves;
      const signature = entry.signature ?? reusable?.signature ?? String(++serial), same = !!reusable && sameValue(reusable.config, config);
      const free = (name: string, value: unknown = null) => value === null && slots[name].free ? undefined : value, shown = ([name]: readonly [string, unknown]) => ![...spec.unused ?? [], ...spec.stray ?? []].includes(name);
      const locals = Object.freeze(Object.fromEntries(Object.entries(own).filter(shown).map(([name, value]) => [name, free(name, snapshot(value, name, true))])));
      const wired = new Set(def.connected);
      const wires = bindings.filter((binding): binding is Wire => !!binding[1]), asked = Object.fromEntries([...Object.keys(args), ...Object.keys(inputs)].map((name): readonly [string, string] => [name, name]).concat( Object.entries(def.names).flatMap(([key, names]) => names.map((name): readonly [string, string] => [name, key]))));
      if (local) for (const key in locals) {
        const descriptor = Object.getOwnPropertyDescriptor(local.node, key);
        if (!descriptor?.configurable || !descriptor.writable) continue;
        let value = descriptor.value;
        if (value && typeof value === "object") {
          if (value === local.initial[key]) value = snapshot(value, key);
          (local.changed ??= new Set()).add(key);
        }
        Object.defineProperty(local.node, key, {
          enumerable: descriptor.enumerable, configurable: true,
          get() {
            const runner = watch.node?.draft?.runner;
            if (runner?.def.local === local) runner.hands.note(asked[key]);
            return value;
          },
          set(next) {
            if (next !== value) (local.changed ??= new Set()).add(key);
            value = next;
          },
        });
      }
      const fixed = localValues(Object.fromEntries(bindings.filter(shown).map(([name]) => [name, wired.has(name) ? null : free(name)])), locals, wired);
      const current = (saved: Config, skipWires = false) => {
        if (!local?.changed || local.install) return saved;
        let next: Record<string, unknown> | undefined;
        for (const key of local.changed) if (Object.hasOwn(saved, key) && Object.hasOwn(local.node, key) && !(skipWires && wired.has(key))) {
          const value = local.node[key];
          if (!sameValue(value, saved[key])) (next ??= { ...saved })[key] = value === undefined ? value : free(key, snapshot(value, key, true));
        }
        return next ?? saved;
      };
      const step: Step = {
        id, kind,
        dormant: !local && prior && sameValue(prior.args, overrides ?? {}) ? prior : undefined,
        asked,
        held,
        late: new Set(Object.keys(sources).filter(name => sources[name].late)),
        expand, spread,
        doors,
        wants: inputs,
        labels: labels.inputs,
        roles: spec.roles ?? {},
        bindings,
        wires,
        asks: wires.map(([name]) => asked[name]),
        get fixed() { return current(fixed, true); },
        def,
        calm,
        alone: calm && !held.length ? run : undefined,
        runner,
        args,
        get locals() { return current(locals); },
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
        get config() { return current(config); },
        values,
        slots,
        limits,
        types,
        shapes,
        outputs,
        entry: { ...entry, signature },
      };
      if (local) media.remembers = remembers(step);
      if (step.displayTimeout && !same) Object.assign(step, { displayTimeout: undefined, past: { timeout: step.past?.timeout } });
      if (spread.length) runner.records = items.batch(step);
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

  const items = make.items({ weaver, lists, sameValue, admit, trace });

  function remembers(step: Pick<Runner, "def" | "config" | "wants">) {
    const local = step.def.local!;
    if (local.memory) return true;
    const { node, initial } = local;
    for (const key of Reflect.ownKeys(node)) {
      if (typeof key !== "string") return local.memory = true;
      if (Object.hasOwn(step.wants, key) || Object.hasOwn(step.def.names, key)) continue;
      const value = node[key];
      if (Object.hasOwn(local.defaults, key)) {
        if (Object.hasOwn(local.values, key) && sameValue(value, step.config[key])) continue;
        if (value !== initial[key] && sameValue(value, local.defaults[key].value)) continue;
      }
      if (value !== initial[key] || !Object.hasOwn(initial, key) || value && typeof value === "object" && !Object.isFrozen(value)) return local.memory = true;
    }
    for (const key in initial) if (!Object.hasOwn(node, key)) return local.memory = true;
    return false;
  }

  function evaluate(step: Step, raw: readonly unknown[], old: Sample | undefined, clock: Clock, strict: boolean, state: Ticking, ordered = false): Sample | (() => Sample | undefined) {
    if (step.def.local) step.def.local.edited = false;
    const required = strict && (graph.compiled?.required?.has(step.id) ?? true);
    const refused: unknown[] = [], inputs = resolveValues(step, raw, old, refused), empty = () => emptyOutputs(step.outputs);
    const warning = refused.length ? trace(refused[0]) : undefined;
    if (warning !== undefined) refused.length = 0;
    for (const [name, fault] of Object.entries(step.def.local?.rejected ?? {})) refused.push(name + ": " + fault.message + ". Edit the argument or reset it to Default.");
    const previous = old?.previous ?? null, spread = step.spread.length > 0, { tick } = clock;
    const notes: (() => void)[] = [], draft: Draft = { notes, required, ordered, film: strict ? clock : null, effects: old?.drawn === undefined ? undefined : { drawn: old.drawn }, ticking: state.ticking, plan: state.plan, scope: state.scope };
    if (warning !== undefined) draft.error = warning;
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
      if (runs) reads.begin();
      clocks.enter(clock);
      try {
        if (refused.length) throw refused[0];
        if (timeout) throw new Retold(timeout.error);
        const result = answer ? answer() : step.run(inputs, previous, draft) as Results;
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
          events: draft.events, ordered: draft.ordered, route: draft.route, diagram: draft.diagram, place: draft.place,
          tick, timed: Math.max(clocks.leave(), draft.timed ?? 0), recorded: draft.recorded, drawn,
          previous: { inputs: taken, outputs: value },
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
          whole = false;
          media.last = before;
          if (frame.proofs && !(media.checked && frame.proofs.isSubsetOf(media.checked))) media.checked = frame.proofs;
          throw error;
        }
        if (answer && error instanceof Retold && error.failed) watch.blame?.(error, false);
        if (!troubleOf(error).passing) outside().lost([], trace(error));
        carry(notes);
        outside().saw(step.id, draft.effects?.files, draft.effects?.paths);
        if (required) throw strictly(step, draft.dependency ? new Retold(draft.dependency.message, draft.dependency.by) : error);
        const text = excuse(effectsOf(draft), error, clock);
        if (strict && text && text !== old?.error) warned.push([step.id, text]);
        return { raw, inputs, tick, fault: text, place: troubleOf(error).place ?? draft.place, files: draft.effects?.files, report: draft.reported, timed: timeout ? timeout.timed : Math.max(timed, draft.timed ?? 0), value: empty(), refused: refused.length > 0, error: timeout?.error ?? text, timeout, passing: draft.effects?.passing, drawn: old?.drawn,
          previous: troubleOf(error).passing === "gone" ? null : previous };
      } finally {
        if (step.def.local) media.remembers = remembers(step);
        reads.end(whole);
        frame.draft = undefined;
        leave(null);
      }
    }
  }

  return {
    TRIES, hold, note, stuckAt, enter, leave, each, disable, retry, warned, devices, sound, reels, viewer, film, eyes, savers, namesOf, handing, stopped, endTurn, runNode, localValues, tools, fullOutputs,
    resolveValues, buildPlan, excuse, evaluate, items,
  };
};
