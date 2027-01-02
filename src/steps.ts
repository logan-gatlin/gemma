import { fileName, type RecordFields, type RecordSample } from "../libraries/core/internal.ts";
import type { Kind, Table } from "../libraries/core/index.ts";
import type { Binding, Calls, Clock, Config, Enclosed, Draft, Effects, Entry, Errand, Fail, Fault, Frame, Instance, Kinds, Media, Memory, NodeInstance, Plan, Results, Runner, Sample, Shared, Source, Spot, Step, Timeout, Owner, Values, Wire } from "./types.ts";

interface Ticking { calls?: Calls; readonly play?: { readonly id: string; readonly value: number }; readonly scope?: string; readonly exact?: boolean; readonly plan?: Plan; readonly edited?: boolean; readonly ticking?: boolean }

export default (api: Shared & Values & Kinds & Media) => {
  "use strict";
  const {
    programs, office, lists, watch, probe, clocks, sharing, graphics, Retold, seconds, troubleOf, tookTooLong, resolve, disk, denied = {}, make, graph, outside, wait, definitions, installed,
    atKey, sameValues, copy, resource, trace, strictly, emptyOutputs, mapRecord, snapshot, common, limited, Reading, hand,
    longPorts, answerOf, checkedOutputs, admit, kept, pictures, sameValue, bundler, recording = () => null,
  } = api, fail: Fail = api.fail;
  const { freezeTree, dictionary } = lists, TRIES = 2;
  let now = 0;
  const nodeCode = (step: Step, display = false) => 2 * (step.index ?? 0) + (display ? 2 : 1);
  function enter(step: Step, raw: readonly unknown[] | undefined, { clock, data, display = false, cache, draft }: Partial<Pick<Frame, "clock" | "data" | "display" | "cache" | "draft">>) {
    const frame: Frame = { waiting: !!draft?.errand || watch.node?.waiting, step, id: step.id, raw, clock, data, display, shut: display, cache, draft, start: now || clocks.wall(), inner: 0, rested: watch.node?.rested ?? watch.rested };
    watch.node = frame;
    now = 0;
    watch.beat(nodeCode(step, display));
    return frame;
  }

  function leave(outer: Frame | null) {
    if (outer && watch.node) outer.inner += clocks.wall() - watch.node.start;
    watch.node = outer;
    watch.beat(outer ? nodeCode(outer.step, outer.display) : 0);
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
    const known = frame && graph.live.plan.get(frame.step.original?.id ?? frame.id);
    if (!known) throw error;
    const step = frame.display ? frame.step : known;
    const raw = step.host ? frame.draft?.inputs && [frame.draft.inputs] : frame.raw;
    const timeout = disable(step, { ...frame, raw, timed });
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

  function mustWait(timeout: Timeout, raw: readonly unknown[], before: readonly unknown[] | undefined, { edited, ticking }: Ticking) {
    timeout.raw ??= raw;
    const same = sameValues(raw, timeout.raw), clock = !!timeout.timed;
    if (!same && before && !sameValues(raw, before)) {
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

  function place(): Spot | undefined {
    hold();
    const frame = watch.node;
    if (frame?.raw && frame.draft?.runner && !frame.step.def.background) return [frame.id];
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
  const sound = make.sound({ ...reels, snapshot, name: fileName, channel, sharing, program: programs.save, exact: () => !!graph.compiled, ticking: () => !!watch.node?.draft?.ticking });
  function span(rate: number, shifted = false) {
    hold();
    clocks.note();
    return clocks.span(rate, undefined, shifted);
  }
  const savers = make.saver({ ...reels, original: sound.original, changed: id => graph.live.state.changed?.add(id), channel, sharing, closing: api.closing, watch, passes: clocks.note, trace: error => trace(error), copy, printFormat: api.printFormat, isSound: api.isSound, span, warned, program: programs.save });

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
    const value = inputs?.[input];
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
    plot() {
      const draft = watch.node?.draft;
      if (draft && !graph.compiled) return draft.curve ??= {};
    },
    forward(input: string) {
      if (watch.node?.draft) watch.node.draft.route = input;
      return brought("forward", input);
    },
    received(output: string, value: unknown) {
      const { outputs } = own("received").runner!, spec = outputs[output];
      return api.received(spec, value, output);
    },
    column: (input: string, field: string, type?: string) => lists.open(lists.columnOf(brought("column", input), field, type)),
    recordPage,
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
    sourceFile(input: string) {
      const frame = watch.node, source = frame?.step?.entry?.sources?.[input];
      if (!frame || !source) return;
      frame.step.media.names = true;
      const { samples, observed = samples } = graph.live.state;
      const result = (frame.draft?.calls?.samples ?? observed).get(source.node);
      const file = result?.inputs?.file ?? (frame.draft?.plan ?? graph.live.plan).get(source.node)?.locals.file;
      return typeof file === "string" ? file : undefined;
    },
    sourceTitle(input: string) {
      const step = watch.node?.step, source = step?.entry.sources[input];
      if (!step) return;
      step.media.names = true;
      const group = step.entry.sourceGroups?.[input];
      if (group || !source) return group;
      const from = graph.live.plan.get(source.node);
      return from?.entry.title ?? from?.entry.interface.labels.title ?? from?.def.title;
    },
    soundKey(input: string) {
      const source = watch.node?.step.entry.sources[input];
      return input + "." + JSON.stringify([source?.node, source?.port]);
    },
    soundSpan: (rate: number) => span(rate, true),
    scanFile: () => programs.save,
    scanWorker(url: URL) {
      return Reflect.get(globalThis, Symbol.for("gemma.connect"))(url);
    },
    scanColumn(data: Float64Array, count: number) {
      lists.plain(data, count);
    },
    soundFile: sound.open, openFilm: film.open,
    async imageFile(path: string, signal?: AbortSignal) {
      if (!programs.readPicture) throw Error("A web page can't open this kind of picture. Use PNG or JPEG.");
      const picture = await programs.readPicture(programs.film, path, signal);
      api.decoded(picture.data);
      return picture;
    },
    async vectorFile(bytes: Uint8Array, signal: AbortSignal) {
      const reader = Bun.spawn([programs.save, "vector-file"], { stdin: bytes, stdout: "pipe", stderr: "pipe", windowsHide: true, signal });
      const [code, data, error] = await Promise.all([reader.exited, new Response(reader.stdout).text(), new Response(reader.stderr).text()]);
      if (code) throw Error(error.trim() || "Could not read the SVG.");
      return JSON.parse(data);
    },
    elapsed: clocks.elapsed, timeline: clocks.timeline,
    period: () => 1 / (watch.node?.clock?.hz ?? graph.live.hz),
    simulated: () => {
      const seconds = clocks.delta(), clock = watch.node?.clock;
      return !clock?.tick ? 0 : clock.elapsed?.tick === clock.tick ? Math.min(0.25, seconds) : seconds;
    },
    exporting: () => !!(graph.compiled || own("exporting").film),
    ticking: () => own("ticking").ticking !== false,
    soon() { own("soon").timed ||= 1; },
    saver: () => own("saver", "saves").saver ?? savers.here(),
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

  function handing({ def: { names, background, signature }, wants, media }: Pick<Runner, "wants" | "media"> & { readonly def: Pick<Instance, "names" | "background" | "signature"> }) {
    const bundle = bundler(names, wants), grouped = Object.keys(names).length > 0;
    const required = new Set(Object.entries(signature.inputs).flatMap(([name, decl]) => {
      if (decl.optional || decl.absent || decl.kind.type === "any") return [];
      return (atKey(names, name) ?? [name]).filter(key => wants[key] && !api.allowsUndefined(wants[key], decl.kind.type === "conditional"));
    }));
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
      note, required,
      missing(inputs: Results) {
        for (const name of required) if (inputs[name] === undefined) return true;
        return false;
      },
      give(inputs: Results) {
        const row = { ...grouped ? bundle(inputs) : inputs };
        for (const [name, value] of Object.entries(row)) if (value !== null && typeof value === "object") {
          if (lists.isPacked(value) || lists.isTable(value)) Object.defineProperty(row, name, { get: () => take(value, name) });
          else row[name] = take(value, name);
        }
        return new Proxy(Object.freeze(row), access);
      },
    };
  }

  function runNode(runner: Runner, inputs: Results, previous: Memory | null = null, draft: Draft = {}): Results | Promise<Results> {
    if (draft.child) {
      const media = { ...runner.media, reads: draft.errand!.read! };
      media.reads.begin();
      runner = { ...runner, media, hands: handing({ ...runner, media }) };
    }
    const { def, hands } = runner;
    draft.runner = runner;
    draft.inputs = inputs;
    if (def.background && runner.media.remembers) runner.media.reads.heard?.("");
    if (watch.node) watch.node.draft = draft;
    const local = def.local;
    if (!local) throw def.error;
    if (watch.node?.step.runner !== runner && hands.missing(inputs)) return emptyOutputs(runner.outputs);
    const row = hands.give(inputs);
    const execute = () => {
      local.revision++;
      return local.execute?.(row);
    };
    if (def.background) return resume(runner, inputs, row, previous, draft, execute);
    let result;
    try {
      result = execute();
    } catch (error) {
      draft.threw = true;
      throw error;
    }
    return endRun(runner, result, draft);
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
      await untilClosed(turn, async () => {
        turn.controller.abort();
        if (!turn.iterator) return;
        let result = await turn.iterator.return(undefined);
        while (!result.done) result = await turn.iterator.next();
      });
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
    const local = draft.child ?? draft.runner?.def.local;
    if (!local?.turn) return;
    const turn = local.turn;
    local.turn = undefined;
    if (turn.iterator) await closeTurn(turn, draft);
  }

  async function resume(runner: Runner, inputs: Results, given: Results, previous: Memory | null, draft: Draft, execute: () => unknown) {
    const local = runner.def.local!;
    const holder = draft.child ?? local;
    let turn = holder.turn;
    if (turn?.iterator && !draft.again) {
      const { names } = runner.def, old = turn;
      turn.changed ||= turn.names.values().some(name => (atKey(names, name) ?? [name]).some(key => !sameValue(inputs[key], old.inputs[key]))) ||
        turn.files.entries().some(([file, stamp]) => !outside().fits(file, stamp));
    }
    if (!turn?.iterator || draft.again || turn.heeds && turn.changed) {
      await endTurn(draft);
      const fault = draft.required && (draft.fault ?? draft.cleanup?.splice(0).join("\n"));
      if (fault) throw fault;
      turn = holder.turn = { key: ++owner, controller: new AbortController(), draft, inputs, names: new Set<string>(), files: new Map<string, string>(), paths: new Set<string>() };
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
    let executing = true;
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
      executing = false;
      if (!controller.signal.aborted) return endRun(runner, value, draft);
    } catch (error) {
      if (!controller.signal.aborted) {
        draft.threw = executing;
        await closeTurn(turn, draft);
        if (runner.def.generator && isLate(error)) {
          clocks.asked[0] = 0;
          throw new Retold(troubleOf(error).message || "The graphics card didn't finish in time.");
        }
        throw error;
      }
    } finally {
      draft.signal?.removeEventListener("abort", abort);
      if (!turn.iterator && holder.turn === turn) holder.turn = undefined;
    }
    await closeTurn(turn, draft);
    draft.skipped = true;
    clocks.note();
    return previous?.outputs ?? emptyOutputs(runner.outputs);
  }

  function endRun(runner: Runner, answer: unknown, draft: Draft) {
    const { outputs, def: { outlets, local } } = runner;
    if (answer !== undefined && (!answer || typeof answer !== "object" || Array.isArray(answer))) fail("execute", "expected an output record");
    const row = answer === undefined ? dictionary() : answerOf(answer) as Record<string, unknown>;
    let kinds = outputs;
    for (const key in row) if (!Object.hasOwn(outputs, key) && !atKey(outlets, key)) fail("execute." + key, "undeclared output");
    if (outlets) {
      const extra = { ...outputs }, lengths: Record<string, number> = {};
      for (const [key, { members, shape }] of Object.entries(outlets)) {
        const values = row[key] === undefined ? [] : row[key];
        if (!Array.isArray(values)) fail("execute." + key, "expected a list");
        if (values.length > 1000) fail(key, "too many sockets");
        lengths[key] = values.length;
        delete row[key];
        for (let i = 0; i < Math.max(values.length, members.length); i++) {
          const name = members[i] ?? key + i;
          extra[name] ??= shape;
          row[name] = values[i];
        }
      }
      kinds = extra;
      if (local) local.lengths = lengths;
    }
    const full = checkedOutputs(kinds, row);
    lists.carrySurvey(api, draft.inputs, full);
    const value = outlets ? api.portioned(outputs, full) : full;
    draft.answered = answer !== undefined;
    if (runner.def.local && remembers(runner)) pictures.retain(runner.def.local.node);
    acceptOutputs(outputs, draft);
    return value;
  }

  function acceptOutputs(outputs: Runner["outputs"], draft: Draft) {
    if (draft.scope !== undefined) for (const name in outputs) (draft.offered ??= new Set()).add(name);
    draft.accept?.();
    if (draft.audio) for (const send of draft.audio.splice(0)) note(send);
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
      if (before && old?.inputs && !from.late && raw[i] === before[i] && !(old.error && step.unsure.has(name))) {
        values[name] = old.inputs[name];
        continue;
      }
      const value = turn ? api.convert(turn, raw[i]) : raw[i];
      try {
        values[name] = admit(step, name, limited(step.limits[name], value));
      } catch (error) {
        refused?.push(error instanceof api.Refused ? error.message : error);
        values[name] = undefined;
      }
    }
    return values;
  }

  let copyNumber = 0;
  interface Mount {
    copies: Set<string>;
    current?: Handle;
  }
  const mounts = new WeakMap<Step, Map<string, Mount>>();
  function detach(step: Step, current?: Step) {
    for (const [key, mount] of mounts.get(step) ?? []) {
      if (current && mounts.get(current)?.get(key) === mount) continue;
      mount.current = undefined;
      abandoned.unregister(mount.copies);
      mount.copies.clear();
    }
    if (!step.claims?.size) return;
    const kept = new Set(current?.inside?.map(child => child.copies));
    for (const [id, copies] of step.claims) if (copies && !kept.has(copies)) {
      api.leaveCopy(id);
      step.claims.delete(id);
    }
  }
  function attached(mount: Mount): Handle {
    return {
      display: () => mount.current?.display(),
      copy: () => mount.current?.copy() ?? attached(mount),
      execute: row => mount.current?.execute(row),
    };
  }
  function installSlots(host: Step, plan: Plan, before?: Plan) {
    const { local } = host.def, slots = host.entry.interface.slots;
    if (!slots) return;
    const prior = before?.get(host.id);
    const held = prior && prior.def.local === local ? mounts.get(prior) : undefined;
    const next = new Map<string, Mount>();
    mounts.set(host, next);
    for (const [field, view] of Object.entries(slots)) {
      const handles = view.items.map(item => {
        const group = host.entry.enclosed?.[item.node];
        const key = JSON.stringify([field, item.node]), child = plan.get(item.node);
        const prior = before?.get(item.node);
        const mount: Mount = (child?.def.local === prior?.def.local && held?.get(key)) || { copies: new Set() };
        next.set(key, mount);
        if (group) {
          mount.current = groupHandle(host, field, item, group, plan, mount);
          return attached(mount);
        }
        if (!child) return fail(field, "missing card " + item.node);
        child.host = host;
        child.copies = mount.copies;
        const decl = host.def.signature.slots[field];
        if (decl && "row" in decl.inputs && decl.inputs.row === host.def.signature.inputRow) {
          for (const [key, name] of Object.entries(item.inputs ?? {})) {
            if (decl.rack) {
              if (!host.roles[key]) host.runner.hands.required.add(key);
              continue;
            }
            if (host.slots[key] && child.slots[name]) {
              const slot = Object.assign(host.slots[key], child.slots[name]);
              if (host.wired.has(key)) Reflect.set(host.limits, key, common(api.cableLimits(slot.port ?? slot.kind, host.entry.typed[key])));
            }
            if (child.runner.hands.required.has(name)) host.runner.hands.required.add(key);
          }
        }
        mount.current = childHandle(host, field, item, child);
        return attached(mount);
      });
      if (local) local.node[field] = view.rack ? handles : handles[0];
    }
  }

  function displayChild(host: Step, field: string, child: string) {
    const frame = watch.node;
    if (frame?.display && frame.step.def.local === host.def.local && frame.step.drawChild) return frame.step.drawChild(field, child);
    return fail(field, "display is only available while drawing the host");
  }

  function slotResult(key: string, type: Kind, actual?: Kind) {
    const exact = !!type && !type.optional && !type.union && sameValue(type, actual);
    return {
      key, type, exact,
      give(item: unknown) {
        if (item === undefined) return;
        return hand(type, exact && !probe.on ? item : api.fitted(type, item, key));
      },
    };
  }

  function groupHandle(host: Step, field: string, binding: Binding, group: Enclosed, plan: Plan, mount: Mount) {
    const view = host.entry.interface.slots![field], members = new Set(group.members);
    const incoming = Object.entries(binding.inputs ?? {}).flatMap(([key, name]) =>
      (group.inputs[name] ?? []).map(end => ({ key, end })));
    const all = [...plan.values()].filter(step => members.has(step.id));
    const roots = new Map(all.map(step => {
      let root = step;
      while (root.host && members.has(root.host.id)) root = root.host;
      return [step.id, root];
    }));
    const routes = Map.groupBy(all.map(step => {
      const root = roots.get(step.id)!;
      const offers = incoming.filter(({ end }) => end.node === step.id);
      const wires = step.wires.filter(([, from]) => !from.late && members.has(from.node) && roots.get(from.node) !== root);
      return { step, root, offers, wires };
    }), entry => entry.root);
    const order: Step[] = [], seen = new Set<Step>();
    function visit(step: Step) {
      if (seen.has(step)) return;
      seen.add(step);
      for (const { wires } of routes.get(step)!) for (const [, from] of wires) visit(roots.get(from.node)!);
      order.push(step);
    }
    for (const root of routes.keys()) visit(root);
    const index = new Map(order.map((step, i) => [step.id, i]));
    const flat = order.length === all.length && order.every(preparable);
    const outgoing = Object.entries(binding.outputs ?? {}).map(([key, name]) => {
      const source = group.outputs[name], actual = flat && source ? plan.get(source.node)?.outputs[source.port] : undefined;
      return { source, ...slotResult(key, view.wants[key], actual) };
    });
    const steps = order.map(step => {
      step.host = host;
      step.copies = mount.copies;
      const feeds = routes.get(step)!, { offers, wires } = feeds.find(entry => entry.step === step)!;
      const source = flat && !offers.length && wires.length === 1 ? wires[0][1] : undefined;
      const inputs = source ? { [source.port]: wires[0][0] }
        : Object.fromEntries([...offers.map(({ end }) => end.port), ...wires.map(([name]) => name)].map(name => [name, name]));
      const outputs = Object.fromEntries(Object.keys(step.outputs).map(name => [name, name]));
      const handle = childHandle(host, field, { node: step.id, inputs, outputs }, step, undefined, true);
      return { step, feeds, handle, source, at: source && index.get(source.node) };
    });
    type Part = typeof steps[number];
    function build(parts: Part[]) {
      return {
        display: () => displayChild(host, field, binding.node),
        copy: () => build(parts.map(part => ({ ...part, handle: part.handle.copy() }))),
        execute(row: Results) {
          if (!mount.current) return;
          if (view.errors[binding.node]) throw view.errors[binding.node];
          const calls = watch.node?.draft?.calls ?? fail(field, "execute is only available during a host call");
          const local: (Results | undefined)[] = [];
          const values = flat && !probe.on ? undefined : calls.values ??= new Map();
          if (values) for (const id of members) values.delete(id);
          const read = (source: Source) => (values ? values.get(source.node) : local[index.get(source.node)!])?.[source.port];
          for (const { step, feeds, handle, source, at } of parts) {
            if (source) {
              const previous = values ? values.get(source.node) : local[at!];
              local.push(handle.execute(previous ?? dictionary()));
              continue;
            }
            const given = dictionary();
            for (const { step: target, offers, wires } of feeds) {
              if (!offers.length && !wires.length) continue;
              const fields = target === step ? given : dictionary();
              for (const { key, end } of offers) fields[end.port] = row[key];
              for (const [name, from] of wires) fields[name] = read(from);
              if (target !== step) (calls.feeds ??= new Map()).set(target.id, fields);
            }
            local.push(handle.execute(given));
          }
          const result = dictionary();
          for (const { key, source, give } of outgoing) result[key] = give(source && read(source));
          return result;
        },
      };
    }
    return build(steps);
  }

  function finishCalls(host: Step, draft: Draft, missing = false) {
    const calls = draft.calls;
    if (!calls) return;
    draft.calls = undefined;
    const { samples, changed, finish } = calls;
    for (const child of host.inside ?? []) {
      if (finish.has(child.id)) continue;
      const old = samples.get(child.id), raw = calls.read(child);
      const refused: unknown[] = [], inputs = resolveValues(child, raw, undefined, refused);
      const error = refused.length ? trace(refused[0]) : undefined;
      const tick = watch.node?.clock?.tick;
      if (old?.timed) draft.timed = Math.max(draft.timed ?? 0, old.timed);
      if (child.timeout) {
        samples.set(child.id, { raw, inputs, tick, value: emptyOutputs(child.outputs), error: child.timeout.error, timeout: child.timeout });
      } else if (old && !missing && !old.timeout) {
        const shown = { ...inputs };
        for (const key of child.entry.clips ?? []) shown[key] = old.inputs?.[key];
        samples.set(child.id, { ...old, raw, inputs: shown, tick, offered: undefined, refused: !!error, error: error ?? (old.refused ? old.fault : old.error) });
      } else samples.set(child.id, { raw, inputs, tick, error, refused: !!error, timed: old?.timed, value: emptyOutputs(child.outputs), previous: old?.previous, drawn: old?.drawn });
      changed?.add(child.id);
      outside().releaseChild?.(child.id);
    }
    const claims: NonNullable<Step["claims"]> = new Map();
    for (const [id, complete] of [...finish].reverse()) claims.set(id, complete());
    for (const [id, copies] of host.claims ?? []) if (!finish.has(id)) {
      if (copies) api.leaveCopy(id);
      else outside().releaseChild?.(id);
    }
    host.claims = claims;
  }

  interface Answer {
    inputs: Results;
    value?: Results;
    fault?: { error: unknown };
    result: Pick<Draft, "answered" | "reported" | "offered" | "effects" | "error" | "timed">;
  }
  interface Lane {
    turn?: Owner;
    sent?: Results;
    tick?: number;
    pending?: Errand;
    latest?: Answer;
    fallback?: Answer;
    last?: boolean;
    abandoned?: boolean;
  }
  interface Replies {
    owner?: NodeInstance;
    copies?: Set<string>;
    structure: string;
    settings: Config;
    rows: (Lane | undefined)[];
  }
  const replies = new WeakMap<NodeInstance, Replies>();
  const abandoned = new FinalizationRegistry<{ id: string; copies: Set<string>; instance?: WeakRef<NodeInstance> }>(({ id, copies, instance }) => {
    if (!copies.delete(id)) return;
    const local = instance?.deref();
    if (!local) return;
    for (const lane of replies.get(local)?.rows ?? []) if (lane) {
      if (lane.pending) lane.abandoned = true;
      else api.retire(lane);
    }
  });

  function submit(child: Step, state: Lane, inputs: Results, clock: Clock, draft: Draft) {
    const { pending, latest } = state;
    if (pending) {
      if (pending.item?.read && !sameValue(inputs, pending.inputs)) pending.controller.abort();
      return;
    }
    if (state.sent && sameValue(state.sent, inputs) && (!latest?.result.timed || state.tick === clock.tick)
      && !latest?.result.effects?.files?.entries().some(([file, stamp]) => !outside().fits(file, stamp))) return;
    const job: Draft = {
      child: state, notes: [], calls: draft.calls && { ...draft.calls, finish: new Map() },
      film: draft.film, scope: draft.scope, plan: draft.plan, ticking: draft.ticking, required: draft.required,
    };
    const answer = wait(child, inputs, clock, job, latest?.value ? { inputs: latest.inputs, outputs: latest.value } : null);
    const run = state.pending = job.errand!;
    state.sent = inputs;
    state.tick = clock.tick;
    void run.work!.then(() => {
      state.pending = undefined;
      let value: Results | undefined, fault: Answer["fault"];
      try {
        value = answer();
        if (run.cancelled || run.controller.signal.aborted || job.skipped) return;
        finishCalls(child, job);
        const trouble = carry(job.notes!.splice(0));
        if (trouble) throw trouble.error;
      } catch (error) {
        fault = { error };
        finishCalls(child, job);
      } finally {
        if (run.cancelled || run.controller.signal.aborted || job.skipped) state.sent = undefined;
        else {
          const { answered, reported, offered, effects, error, timed } = job;
          state.fallback = undefined;
          state.latest = { inputs, value, fault, result: { answered, reported, offered, effects, error, timed } };
        }
        if (state.abandoned) api.retire(state);
        if (!run.cancelled) {
          const root = child.host ?? child;
          if (root.def.local) root.def.local.edited = true;
          watch.ready?.();
        }
      }
    });
  }

  function batch(child: Step, state: Replies, port: string | undefined, clock: Clock, draft: Draft) {
    const previous = state.rows, used = new Set<Lane>();
    const next: { inputs?: Results; lane?: Lane; last?: Answer }[] = [];
    const byInput = new Map<unknown, Set<Lane>>();
    const key = (row: Results) => {
      const item = port && row[port];
      return item && typeof item === "object" && !api.buffers.has(item) ? undefined : item;
    };
    const index = (lane: Lane, inputs: Results) => {
      const item = key(inputs);
      let group = byInput.get(item);
      if (!group) byInput.set(item, group = new Set());
      group.add(lane);
    };
    for (const lane of previous) if (lane) {
      if (lane.sent) index(lane, lane.sent);
      if (lane.latest && lane.sent !== lane.latest.inputs && !sameValue(lane.latest.inputs, lane.sent)) {
        const { latest } = lane;
        index({ latest, sent: latest.inputs }, latest.inputs);
      }
    }
    return {
      skip() { next.push({}); },
      call(inputs: Results) {
        const group = byInput.get(key(inputs));
        const lane = group?.values().find(item => sameValue(item.sent, inputs));
        if (lane) {
          group!.delete(lane);
          used.add(lane);
        }
        const prior = previous[next.length];
        const last = lane?.latest && sameValue(lane.latest.inputs, inputs) ? lane.latest : prior?.latest ?? prior?.fallback;
        next.push({ inputs, lane, last });
        return last;
      },
      finish() {
        state.rows = next.map(({ inputs, lane, last }, index) => {
          if (!inputs) return;
          const prior = previous[index];
          if (!lane) lane = prior && !used.has(prior) ? prior : {};
          lane.fallback = lane.latest ? undefined : last;
          lane.last = index === next.length - 1;
          used.add(lane);
          submit(child, lane, inputs, clock, draft);
          if (lane.pending) draft.timed ||= 1;
          return lane;
        });
        for (const lane of previous) if (lane && !used.has(lane)) api.retire(lane);
      },
    };
  }

  interface Handle {
    execute(row: Results): Results | undefined;
    copy(): Handle;
    display(): unknown;
  }

  function copyHandle(host: Step, field: string, binding: Binding, original: Step, grouped: boolean): Handle {
    const id = original.id + "/copy" + ++copyNumber, copies = original.copies!;
    let source: Step, current: Handle, local: NodeInstance | undefined;
    const rebuild = (parent: Step, step: Step) => {
      const before = local;
      const now = installed(step.entry, step.def, source?.def.local === step.def.local ? before : undefined);
      if (!now.local) throw now.error;
      local = now.local;
      if (before !== local || !sameValue(source.entry.interface.slots, step.entry.interface.slots)) {
        for (const key of Object.keys(step.def.signature.slots)) {
          const node = step.def.local?.node[key] as Handle | Handle[] | undefined;
          local.node[key] = Array.isArray(node) ? node.map(item => item.copy()) : node?.copy();
        }
      }
      const def = { ...step.def, local }, media = { ...step.media, last: null, reads: new Reading(step.media.reads.names) };
      const runner = { ...step.runner, id, def, media };
      runner.hands = handing(runner);
      const replica: Step = {
        ...step, id, def, runner, media, original: step,
        get fixed() { return step.fixed; },
        run: (values, prior, draft) => runNode(runner, values, prior, draft),
      };
      const next = !grouped && parent.entry.interface.slots?.[field]?.items.find(item => item.node === step.id);
      source = step;
      current = childHandle(parent, field, next || binding, replica, id, grouped);
    };
    rebuild(host, original);
    const handle: Handle = {
      display: () => copies.has(id) ? current.display() : undefined,
      copy: () => copies.has(id) ? copyHandle(host, field, binding, source, grouped) : attached({ copies }),
      execute(row) {
        if (!copies.has(id)) return;
        const step = (graph.compiled ?? graph.live).plan.get(original.id);
        const parent = watch.node?.step;
        if (!parent || !step?.host || step.host !== (parent.host ?? parent)) return;
        if (step !== source) rebuild(parent, step);
        return current.execute(row);
      },
    };
    copies.add(id);
    abandoned.register(handle, { id, copies, instance: local && new WeakRef(local) }, copies);
    return handle;
  }

  function preparable({ calm, def, wires, entry: { interface: spec } }: Step) {
    return calm && !def.plays && !spec.channels && !spec.speakers?.length && !spec.files?.length && !wires.some(([, wire]) => wire.late);
  }

  function childHandle(host: Step, field: string, binding: Binding, child: Step, copyId?: string, grouped = false): Handle {
    const view = host.entry.interface.slots![field], id = copyId ?? child.id;
    const original = child.original ?? child;
    const clipError = view.errors[binding.node];
    const mapped = Object.entries(binding.inputs ?? {}), wanted = Object.entries(binding.outputs ?? {});
    const slot = host.def.signature.slots[field];
    const groups = !grouped && slot && "row" in slot.inputs && slot.inputs.row === host.def.signature.inputRow ? Object.entries(host.def.names) : [];
    const bundle = !grouped && host.def.outlets && slot && "row" in slot.outputs && slot.outputs.row === host.def.signature.outputRow
      ? bundler(namesOf(host.def.outlets), host.outputs) : undefined;
    const inputs = mapped.map(([key, name]) => {
      const limit = child.limits[name] ?? child.wants[name];
      return { key, name, turn: child.turns[name], type: limit?.type, hold: limit && api.holdOf(limit), unsure: child.unsure.has(name), required: child.runner.hands.required.has(name) };
    });
    const { runner, def, media } = child, local = def.local;
    const simple = preparable(child) && !groups.length && !bundle && !def.outlets && !Object.keys(def.names).length;
    const results = wanted.map(([key, name]) => ({
      name, ...slotResult(key, grouped ? child.outputs[name] : view.wants[key], simple ? child.outputs[name] : undefined),
    }));
    const constants = [...runner.hands.required].filter(key => !inputs.some(input => input.name === key));
    const missingConstant = () => constants.some(key => base[key] === undefined);
    const needed = inputs.filter(input => input.required);
    const single = simple && inputs.length === 1 && !inputs[0].turn && !inputs[0].unsure && !inputs[0].hold ? inputs[0] : undefined;
    const numeric = simple && Object.values(child.outputs).every(kind => kind.type === "number" || kind.type === "boolean"
      || kind.type === "vector" && kind.items?.type === "number");
    const result = numeric && results.length === 1 && (results[0].type?.type === "any" || results[0].exact) ? results[0] : undefined;
    let reply = local && def.background ? replies.get(local) : undefined;
    if (local && def.background && (!reply || reply.owner !== host.def.local || reply.copies !== child.copies || reply.structure !== child.structure || !sameValue(reply.settings, child.values))) {
      replies.set(local, reply = { owner: host.def.local, copies: child.copies, structure: child.structure, settings: child.values, rows: [] });
    }
    let batchOfCalls: ReturnType<typeof batch> | undefined;
    const first = single && result && ["number", "boolean", "vector"].includes(single.type);
    const number = first && (child.wants[single.name]?.type === "number" || child.types[single.name]?.type === "number");
    const compact = first || simple && !longPorts(child.wants).length;
    const others = first ? Object.keys(child.wants).filter(name => name !== single.name) : [];
    const only = result && Object.keys(child.outputs).length === 1 && result.name;
    let ready = false, quick = false, missing = false, rejected = false;
    const read = (row: Results, base: Results) => {
      const given = { ...base };
      if (groups.length) {
        const flat = { ...row };
        for (const [key, members] of groups) {
          const values = row[key];
          if (Array.isArray(values)) members.forEach((name, i) => { flat[name] = values[i]; });
        }
        row = flat;
      }
      for (const { key, name, turn, hold, unsure } of inputs) {
        const value = turn ? api.convert(turn, row[key]) : row[key];
        try {
          const held = hold?.(value) ?? value;
          const item = unsure ? admit(child, name, held) : held;
          given[name] = ready && item && typeof item === "object" ? lists.open(item) : item;
        } catch (error) {
          draft.error = trace(error);
          given[name] = undefined;
        }
      }
      return given;
    };
    let current: Calls | undefined, raw: readonly unknown[], base: Results, draft: Draft, frame: Frame;
    let clock: Clock, zero: Clock, outer: Draft, old: Sample | undefined, previous: Memory | null = null;
    let tick = -1, value: Results | undefined, last: Results | undefined, elapsed: number | undefined;
    const wake = () => { draft.timed = 2; };
    const call = () => {
      if (!local) throw def.error;
      local.revision++;
      const answer = local.execute?.(ready ? Object.freeze(last!) : runner.hands.give(last!));
      if (quick && answer && typeof answer === "object" && Object.getPrototypeOf(answer) === Object.prototype) {
        const fields: Record<string, unknown> = { ...answer };
        for (const key in fields) {
          if (only ? key !== only : !Object.hasOwn(child.outputs, key)) return endRun(runner, fields, draft);
          const value = fields[key], kind = child.outputs[key];
          if (value === 0) fields[key] = 0;
          if (value === undefined || (kind.type === "number" ? Number.isFinite(value) : typeof value === kind.type)) continue;
          if (kind.type !== "vector" || !Array.isArray(value) || value.length !== kind.length) return endRun(runner, fields, draft);
          const vector = value.slice();
          for (let i = 0; i < vector.length; i++) {
            if (!Number.isFinite(vector[i])) return endRun(runner, fields, draft);
            if (vector[i] === 0) vector[i] = 0;
          }
          fields[key] = lists.own(vector);
        }
        draft.answered = true;
        acceptOutputs(child.outputs, draft);
        return fields;
      }
      return endRun(runner, answer, draft);
    };
    const finish = () => {
      const calls = current!;
      current = undefined;
      batchOfCalls?.finish();
      batchOfCalls = undefined;
      const result = value ?? emptyOutputs(child.outputs);
      if (local) {
        local.edited = false;
        media.remembers = remembers(runner);
        if (quick && media.remembers) pictures.retain(local.node);
      }
      media.reads.end(true);
      if (draft.timed) outer.timed = Math.max(outer.timed ?? 0, draft.timed);
      if (draft.effects?.files) for (const [name, stamp] of draft.effects.files) (effectsOf(outer).files ??= new Map()).set(name, stamp);
      if (draft.effects?.paths) for (const path of draft.effects.paths) (effectsOf(outer).paths ??= new Set()).add(path);
      if (value) previous = { inputs: last!, outputs: value };
      if (!copyId) {
        media.last = frame;
        calls.samples.set(id, {
          slot: { tick: clock.tick, elapsed }, inputs: last, raw, value: result, tick: clock.tick, previous, timeout: original.timeout, refused: rejected, answered: draft.answered, offered: draft.offered, timed: draft.timed, error: draft.fault ?? draft.error,
          fault: draft.fault, files: draft.effects?.files, passing: draft.effects?.passing, drawn: draft.effects?.drawn, report: draft.reported,
        });
        calls.changed?.add(id);
      }
      if (clock.look === undefined) {
        if (!value) outside().releaseChild?.(id);
        outside().saw(id, draft.effects?.files, draft.effects?.paths);
      }
      frame.draft = undefined;
      draft.calls = undefined;
      return copyId ? child.copies : undefined;
    };
    function prepare(calls: Calls, parent: Frame) {
      current = calls;
      raw = calls.read(child);
      old = copyId ? undefined : calls.samples.get(id);
      const refused: unknown[] = [];
      base = resolveValues(child, raw, old, refused);
      ready = compact && !probe.on;
      quick = ready && numeric;
      if (ready) {
        missing = missingConstant();
        base = { ...runner.hands.give(base) };
      }
      outer = parent.draft!;
      clock = calls.clock;
      zero = { ...clock, delta: 0 };
      draft = { calls, runner, required: outer.required, film: outer.film, notes: outer.notes, scope: outer.scope, ticking: outer.ticking, plan: outer.plan };
      rejected = refused.length > 0;
      if (rejected) draft.error = trace(refused[0]);
      frame = { id, step: child, clock, raw, draft, display: false, shut: false, start: parent.start, inner: 0, rested: parent.rested };
      media.reads.begin();
      media.reads.all();
      if (reply) batchOfCalls = batch(child, reply, inputs[0]?.name, clock, draft);
      calls.finish.set(id, finish);
    }
    return {
      display: () => displayChild(host, field, child.id),
      copy: () => copyHandle(host, field, binding, original, grouped),
      execute(row: Results) {
        const parent = watch.node, calls = parent?.draft?.calls;
        if (!parent || !calls) return fail(field, "execute is only available during a host call");
        if (current !== calls) prepare(calls, parent);
        elapsed = undefined;
        value = undefined;
        draft.answered = false;
        try {
          if (clipError) throw clipError;
          const feeds = calls.feeds?.get(binding.node);
          if (feeds) {
            const given = { ...base };
            for (const [name, value] of Object.entries(feeds)) {
              const turn = child.turns[name];
              given[name] = admit(child, name, limited(child.limits[name] ?? child.wants[name], turn ? api.convert(turn, value) : value));
            }
            base = ready ? lists.bare(given) : given;
            if (ready) missing = missingConstant();
          }
          if (ready && single) {
            const { key, name, required } = single;
            let item = row[key];
            if (number && item !== undefined && !Number.isFinite(item)) item = api.fitted(child.wants[name], item, key);
            else if (item && typeof item === "object") item = lists.open(item);
            if (first && others.length < 2) last = others.length ? { [name]: item, [others[0]]: base[others[0]] } : { [name]: item };
            else {
              const given = { ...base };
              given[name] = item;
              last = given;
            }
            draft.inputs = last;
            if (missing || required && item === undefined) return;
          } else {
            last = draft.inputs = read(row, base);
            if (ready ? missing || needed.some(input => last![input.name] === undefined) : runner.hands.missing(last)) {
              batchOfCalls?.skip();
              return;
            }
          }
          const { timeout } = original;
          if (timeout) {
            const prior = calls.samples.get(original.id), edited = calls.edited && prior?.timeout === timeout;
            if (mustWait(timeout, [last], prior?.inputs && [prior.inputs], { edited, ticking: draft.ticking })) {
              draft.fault = timeout.error;
              if (timeout.waiting) wake();
              return;
            }
            retry(original, "timeout");
          }
          const when = tick === clock.tick ? zero : clock;
          tick = clock.tick;
          frame.clock = when;
          watch.node = frame;
          if (watch.limited) watch.at?.(nodeCode(original));
          if (batchOfCalls) {
            const answer = batchOfCalls.call(last);
            draft.reported = answer?.result.reported;
            draft.offered = answer?.result.offered;
            if (!answer) return;
            const { result, fault } = answer;
            if (result.effects?.files) for (const [path, stamp] of result.effects.files) (effectsOf(draft).files ??= new Map()).set(path, stamp);
            if (result.effects?.paths) for (const path of result.effects.paths) (effectsOf(draft).paths ??= new Set()).add(path);
            if (result.error) draft.error = result.error;
            if (fault && sameValue(answer.inputs, last)) throw fault.error;
            value = answer.value;
            draft.answered = result.answered;
          } else {
            const start = probe.on ? probe.now() : 0, at = clocks.wall();
            try { value = clocks.within(when, call, wake); }
            finally {
              elapsed = clocks.wall() - at;
              if (start) probe.add("execute", original.id, start);
              probe.ran("execute", original.id, elapsed);
            }
          }
          if (!draft.answered || !value) return;
          if (grouped) return value;
          if (quick && result) return { [result.key]: value[result.name] };
          const answer: Record<string, unknown> = {};
          for (const { key, name, give } of results) answer[key] = give(value[name]);
          return bundle ? bundle(answer) : answer;
        } catch (error) {
          value = undefined;
          media.lastError = draft.fault = trace(error);
          throw error;
        } finally {
          calls.values?.set(original.id, value);
          watch.node = parent;
          if (watch.limited) watch.at?.(nodeCode(parent.step));
        }
      },
    };
  }

  const fieldReaders = new WeakSet<Function>();
  let serial = 0;
  function buildPlan(order: readonly string[], changed: readonly Entry[], previous?: { readonly plan: Plan }, heard?: (name: string) => void) {
    const entries = new Map(changed.map(entry => [entry.id, entry]));
    const before = previous?.plan, plan: Plan = new Map();
    const cables = Map.groupBy(order.flatMap(id => Object.values((entries.get(id) ?? before?.get(id)?.entry)?.sources ?? {})), ({ node }) => node);
    const linked = new Map([...cables].map(([id, ends]) => [id, [...new Set(ends.map(({ port }) => port))].sort()]));
    const renamed = new Set<string>(), present = new Set(order);
    const rebuild = (id: string) => {
      const old = before?.get(id);
      if (old && present.has(id) && !entries.has(id)) entries.set(id, { ...old.entry, signature: undefined });
    };
    for (const id of order) {
      const old = before?.get(id);
      if (!old) continue;
      const entry = entries.get(id) ?? old.entry;
      if (old.media.names && (!sameValue(old.entry.sourceGroups, entry.sourceGroups) || old.wires.some(([name, { node }]) => {
        if (entry.sourceGroups?.[name]) return false;
        const next = entries.get(node), last = before?.get(node)?.entry;
        return next && (next.title !== last?.title || next.kind !== last?.kind || next.interface.labels.title !== last.interface.labels.title);
      }))) renamed.add(id);
      if (renamed.has(id) || old.host && !present.has(old.host.id) || !sameValue(old.cabled, linked.get(id) ?? [])) rebuild(id);
    }
    for (const [id, entry] of entries) {
      const old = before?.get(id);
      if (old?.host) rebuild(old.host.id);
      for (const child of old?.inside ?? []) rebuild(child.id);
      for (const { items } of Object.values(entry.interface.slots ?? {})) for (const { node } of items) {
        rebuild(node);
        for (const member of entry.enclosed?.[node]?.members ?? []) rebuild(member);
      }
    }
    for (const id of order) {
      const old = before?.get(id), entry = entries.get(id);
      if (!entry) {
        plan.set(id, old ?? fail(id, "missing plan entry"));
        continue;
      }
      const cabled = linked.get(id) ?? [];
      const { kind, sources, actual: shapes, typed, held = [], unsure = [], turns = {}, doors = [], interface: spec } = entry;
      const { config: saved, groups, labels, words, refused, args: overrides, values: edited, locals: preset = {}, ...ports } = spec, connected = Object.freeze([...Object.keys(sources), ...entry.clips ?? []]), inputs = mapRecord(spec.inputs, "inputs", common), outputs = mapRecord(spec.outputs, "outputs", common);
      const known = definitions.get(kind) ?? fail(kind, "unknown node kind");
      const prior = old?.def.create === known.create && old.entry.owner === entry.owner && sameValue(old.entry.interface.variables, spec.variables)
        ? old.def.local ?? old.dormant : undefined;
      const now = entry.portError !== undefined
        ? { slots: {}, values: {}, config: saved, locals: preset, facts: { types: {}, def: { names: {} } }, local: undefined, error: entry.portError }
        : installed(entry, known, prior);
      const { slots: declares, values, facts: { types, def: { names } }, local, error, config, locals: own } = now;
      const def: Instance = !local
        ? { ...known, names, connected, background: false, generator: false, saves: false, error }
        : { ...known, ...local.mode, names, connected, local, outlets: spec.outputGroups };
      const bindings = Object.keys(inputs).map((name): readonly [string, Source | null] => [name, atKey(sources, name) ?? null]);
      freezeTree([shapes, config]);
      const slots = mapRecord(declares, "inputs", slot => ({ ...slot, kind: common(slot.kind) }));
      const limits = Object.fromEntries(connected.filter(name => Object.hasOwn(slots, name)).map(name => {
        const kind = api.cableLimits(slots[name].port ?? slots[name].kind, typed[name]);
        return [name, common(kind)];
      }));
      const args: Config = Object.freeze(Object.fromEntries(Object.entries(values).filter(([name]) => Object.hasOwn(known.args, name))));
      const structure = JSON.stringify([kind, entry.clips, entry.owner, entry.portError, sources, held, ports, Object.keys(args), Object.keys(groups), Object.values(slots).map(({ kind }) => kind), shapes, typed, turns]);
      const alike = old?.structure === structure && (!old.media.tells || sameValue(old.cabled, cabled)) && old.def.create === def.create && old.def.local === local ? old : undefined, reusable = alike && (alike.timeout ? sameValue(alike.values, values) : alike.media.reads.fits(alike.values, values)) ? alike : undefined;
      const members = new Set(Object.values(names).flat());
      const media: Step["media"] = reusable?.media ?? {
        reads: alike?.media.reads ?? new Reading([...Object.keys(args), ...Object.keys(inputs).filter(name => !members.has(name)), ...Object.keys(names)], heard),
        remembers: alike?.media.remembers, tells: old?.media.tells, last: null,
      };
      const runner: Runner = { id, def, config, slots, wants: inputs, outputs, media, hands: handing({ def, wants: inputs, media }) };
      function run(values: Results, previous: Memory | null, draft: Draft) {
        if (def.background) return runNode(runner, values, previous, draft);
        const start = probe.on ? probe.now() : 0, at = clocks.wall();
        let result: Results;
        try {
          result = runNode(runner, values, previous, draft) as Results;
        } finally {
          if (start) probe.add("execute", id, start);
          probe.ran("execute", id, clocks.wall() - at);
        }
        for (const port of held) pictures.hold(result[port]);
        return result;
      }

      const calm = !def.background && !def.saves;
      const signature = entry.signature ?? reusable?.signature ?? String(++serial), same = !!reusable && sameValue(reusable.config, config);
      const shown = ([name]: readonly [string, unknown]) => ![...spec.unused ?? [], ...spec.stray ?? []].includes(name);
      const locals = Object.freeze(Object.fromEntries(Object.entries(own).filter(shown).map(([name, value]) => [name, snapshot(value, name, true)])));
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
        const get = () => {
          const runner = watch.node?.draft?.runner;
          if (runner?.def.local === local) runner.hands.note(asked[key]);
          return value;
        };
        fieldReaders.add(get);
        Object.defineProperty(local.node, key, {
          enumerable: descriptor.enumerable, configurable: true, get,
          set(next) {
            if (next !== value) (local.changed ??= new Set()).add(key);
            value = next;
          },
        });
      }
      const fixed = localValues(Object.fromEntries(bindings.filter(shown).map(([name]) => [name, undefined])), locals, wired);
      const current = (saved: Config, skipWires = false) => {
        if (!local?.changed || local.install) return saved;
        let next: Record<string, unknown> | undefined;
        for (const key of local.changed) if (Object.hasOwn(saved, key) && Object.hasOwn(local.node, key) && !(skipWires && wired.has(key))) {
          const value = local.node[key];
          if (!sameValue(value, saved[key])) (next ??= { ...saved })[key] = snapshot(value, key, true);
        }
        return next ?? saved;
      };
      const step: Step = {
        id, kind,
        claims: prior && local === prior ? old?.claims : undefined,
        dormant: !local && prior && sameValue(prior.args, overrides ?? {}) ? prior : undefined,
        asked,
        held,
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
        unsure: new Set(unsure),
        turns: Object.assign(Object.create(null), turns),
        seen: Object.create(null),
        run,
        structure,
        signature,
        sink: Object.keys(outputs).length === 0 || def.saves,
        layout: same && !renamed.has(id) && sameValue(reusable.doors, doors) && sameValue(reusable.entry.interface.labels, labels) && sameValue(reusable.entry.interface.refused, refused) ? reusable.layout : undefined,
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
      plan.set(id, step);
    }
    let index = 0;
    for (const step of plan.values()) step.index = index++;
    if (entries.values().some(entry => entry.interface.slots)) {
      const installed = new Set<Step>();
      function bind(host: Step) {
        if (installed.has(host)) return;
        installed.add(host);
        for (const view of Object.values(host.entry.interface.slots ?? {})) for (const item of view.items) {
          const child = plan.get(item.node);
          if (child) bind(child);
          for (const id of host.entry.enclosed?.[item.node]?.members ?? []) bind(plan.get(id)!);
        }
        installSlots(host, plan, previous?.plan);
      }
      for (const host of plan.values()) if (entries.has(host.id)) bind(host);
      for (const step of plan.values()) {
        if (!entries.has(step.id)) continue;
        let root = step;
        while (root.host) root = root.host;
        if (root !== step) {
          step.host = root;
          (root.inside ??= []).push(step);
        }
      }
    }
    for (const step of plan.values()) if (!step.host && step.def.local && previous?.plan.get(step.id)?.host) replies.delete(step.def.local);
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


  function remembers(step: Pick<Runner, "def" | "config" | "wants">) {
    const local = step.def.local!;
    if (local.memory) return true;
    const { node, initial } = local;
    for (const key of Reflect.ownKeys(node)) {
      if (typeof key !== "string") return local.memory = true;
      if (Object.hasOwn(step.wants, key) || Object.hasOwn(step.def.names, key) || Object.hasOwn(step.def.signature.slots, key)) continue;
      const value = node[key];
      if (value === undefined && !Object.hasOwn(initial, key)) continue;
      if (Object.hasOwn(local.defaults, key)) {
        if (Object.hasOwn(local.values, key) && sameValue(value, step.config[key])) continue;
        if (sameValue(value, local.defaults[key].value)) continue;
      }
      if (value !== initial[key] || !Object.hasOwn(initial, key) || value && typeof value === "object" && !Object.isFrozen(value)) return local.memory = true;
    }
    for (const key in initial) if (!Object.hasOwn(node, key)) return local.memory = true;
    return false;
  }

  function evaluate(step: Step, raw: readonly unknown[], old: Sample | undefined, clock: Clock, strict: boolean, state: Ticking): Sample | (() => Sample | undefined) {
    if (step.def.local) step.def.local.edited = false;
    const required = strict && (graph.compiled?.required?.has(step.id) ?? true);
    const refused: unknown[] = [], inputs = resolveValues(step, raw, old, refused), empty = () => emptyOutputs(step.outputs);
    const warning = refused.length ? trace(refused[0]) : undefined;
    if (warning !== undefined) refused.length = 0;
    for (const [name, fault] of Object.entries(step.def.local?.rejected ?? {})) refused.push(name + ": " + fault.message + ". Edit the argument or reset it to Default.");
    const previous = old?.previous ?? null, { tick } = clock;
    const notes: (() => void)[] = [], draft: Draft = { notes, calls: state.calls, required, film: strict ? clock : null, effects: old?.drawn === undefined ? undefined : { drawn: old.drawn }, ticking: state.ticking, plan: state.plan, scope: state.scope };
    if (warning !== undefined) draft.error = warning;
    if (old?.reconnected) draft.reconnected = old.reconnected;
    if (state.play?.id === step.id) {
      draft.fresh = true;
      draft.play = state.play.value;
    }
    if (old?.curve) draft.curve = { ...old.curve };
    let timeout: Timeout | undefined;
    if (step.timeout) {
      if (mustWait(step.timeout, raw, old?.raw, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    const missing = step.def.local && step.runner.hands.missing(inputs);
    if (!missing && !refused.length && !timeout && step.def.background) {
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
        if (missing) {
          finishCalls(step, draft, true);
          reads.all();
          if (clock.look === undefined) {
            outside().lost();
            outside().saw(step.id);
          }
          clocks.leave();
          if (strict && draft.error && draft.error !== old?.error) warned.push([step.id, draft.error]);
          return { raw, inputs, tick, value: empty(), error: draft.error, drawn: old?.drawn, previous };
        }
        if (refused.length) throw refused[0];
        if (timeout) throw new Retold(timeout.error);
        const result = answer ? answer() : step.run(inputs, previous, draft) as Results;
        if (!result) {
          whole = false;
          media.last = before;
          return;
        }
        finishCalls(step, draft);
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
        const sample: { -readonly [K in keyof Sample]: Sample[K] } = {
          raw, inputs, value, offered: draft.offered, fault: draft.fault, files: draft.effects?.files, report: draft.reported, error: draft.fault ?? passing?.error ?? draft.error, passing, curve: draft.curve,
          answered: draft.answered, route: draft.route, diagram: draft.diagram, place: draft.place,
          tick, timed: Math.max(clocks.leave(), draft.timed ?? 0), recorded: draft.recorded, drawn,
          previous: { inputs, outputs: value },
        };
        if (!strict) sample.error = pictures.failedIn(value, step.id)?.message ?? sample.error;
        return sample;
      } catch (error) {
        if (!isLate(error)) finishCalls(step, draft);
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
        if (!troubleOf(error).passing) outside().lost(trace(error));
        carry(notes);
        outside().saw(step.id, draft.effects?.files, draft.effects?.paths);
        if (required && (!draft.threw || tookTooLong(error) || draft.dependency || error instanceof Retold && error.failed)) throw strictly(step, draft.dependency ? new Retold(draft.dependency.message, draft.dependency.by) : error);
        const text = excuse(effectsOf(draft), error, clock);
        if (text) media.lastError = text;
        if (strict && text && text !== old?.error) warned.push([step.id, text]);
        return { raw, inputs, tick, fault: text, place: troubleOf(error).place ?? draft.place, files: draft.effects?.files, report: draft.reported, diagram: draft.diagram, timed: timeout ? timeout.timed : Math.max(timed, draft.timed ?? 0), value: empty(), refused: refused.length > 0, error: timeout?.error ?? text, timeout, passing: draft.effects?.passing, drawn: old?.drawn,
          previous: troubleOf(error).passing === "gone" ? null : previous };
      } finally {
        if (runs && !missing && !step.def.background) media.elapsed = clocks.wall() - frame.start;
        if (step.def.local) media.remembers = remembers(step);
        reads.end(whole);
        frame.draft = undefined;
        leave(null);
      }
    }
  }

  return {
    TRIES, hold, note, stuckAt, enter, leave, each, disable, retry, warned, devices, sound, reels, viewer, film, eyes, savers, namesOf, handing, stopped, endTurn, runNode, localValues, tools,
    resolveValues, buildPlan, detach, excuse, evaluate, fieldReaders, remembers,
  };
};
