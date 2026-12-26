export default (api) => {
  "use strict";
  const {
    core: { mustMatch }, weaver, programs, office, lists, watch, probe, clocks, sharing, graphics, Retold, seconds, resolve, disk, denied = {}, make, graph, wait, definitions, barred,
    sameValues, copy, resource, fail, trace, strictly, emptyOutputs, mapRecord, snapshot, shut, wanted, common, valued, rowsOf, empties, tabled, hand,
    longPorts, checkedOutputs, admit, sizeOf, kept, pictures, sameValue, memberOf, bundler, recording = () => null,
  } = api;
  const { freezeTree } = lists;
  let now = 0;
  function enter(step, raw, { clock, data, display = false, cache, draft, look }) {
    watch.node = { step, id: step.id, raw, clock, data, display, shut: display, cache, draft, look, start: now || clocks.wall(), inner: 0, rested: watch.node?.rested ?? watch.rested };
    now = 0;
    watch.beat(2 * step.index + (display ? 2 : 1));
  }

  function leave(outer) {
    if (outer) outer.inner += clocks.wall() - watch.node.start;
    watch.node = outer;
    if (!outer) watch.beat(0);
  }

  watch.again = () => {
    clocks.leave();
    watch.node = null;
    lists.settle();
  };

  function each(items, visit) {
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
    let seen, last = -1;
    while (i < items.length) {
      try {
        watch.limit(batch, Math.ceil(budget + slice));
        now = 0;
      } catch (error) {
        now = 0;
        if (error?.code !== "ERR_SCRIPT_EXECUTION_TIMEOUT") throw error;
        if (i !== last) [seen, last] = [new Set(), i];
        overtime(error, seen);
      }
    }
    return last >= 0;
  }

  function overtime(error, seen) {
    const frame = watch.node, timed = clocks.leave();
    watch.node = null;
    lists.settle();
    const { data, look } = frame ?? {}, progress = data ?? watch.finished;
    const guilty = frame && clocks.wall() - frame.start - frame.inner - watch.starved >= 0.9 * watch.budget;
    if (!guilty && !seen.has(progress)) {
      seen.add(progress);
      if (data) try { each([data], data => data.read()); } catch {}
      return;
    }
    const step = graph.live.plan.get(frame?.id);
    if (!step) throw error;
    if (look) return keepLook(step, frame, stopped(step, "preview"));
    disable(step, { ...frame, timed });
    data?.expire(step.timeout.error);
  }

  function stopped({ def: { title } }, part, stuck = false) {
    const whose = part ? title ? `The ${part} of ${title}` : `This ${part}` : title ?? "This node";
    const what = stuck ? "never finished, so Gemma had to restart its engine" : `took longer than ${seconds(watch.budget)} and was stopped`;
    return `${whose} ${what}. It ${part ? "is drawn" : "runs"} again when an input or a setting changes.`;
  }

  function disable(step, { display, raw, timed, cache }, stuck = false) {
    const key = display ? "displayTimeout" : "timeout", past = step.past?.[key], now = clocks.wall();
    const wait = stuck ? Infinity : past && now < past.until + past.wait ? 2 * past.wait : 5 * watch.budget;
    step[key] = { error: stopped(step, display && "face", stuck), raw, timed, cache, wait, until: now + wait, moving: false, waiting: false };
  }

  function retry(step, key) {
    (step.past ??= {})[key] = step[key];
    step[key] = undefined;
  }

  function mustWait(step, raw, old, { edited, ticking }) {
    const { timeout } = step;
    timeout.raw ??= raw;
    const same = sameValues(raw, timeout.raw), clock = timeout.timed || step.def.everyTick;
    if (!same && old?.raw && !sameValues(raw, old.raw)) {
      if (edited && !(ticking && timeout.moving)) return false;
      if (!edited) timeout.moving = true;
    }
    timeout.waiting = (!same || clock) && timeout.wait < Infinity;
    return !timeout.waiting || clocks.wall() < timeout.until;
  }

  function keepLook(step, { start, look, draft }, fault = null) {
    const at = clocks.wall(), took = at - start, cost = Math.min(took, step.media.look?.took ?? 0);
    const { passing } = draft;
    step.media.look = { made: null, ...look, fault, at, took, cost, drawn: draft.drawn, late: !!passing, waits: !!passing?.trouble, come: passing?.come };
  }

  const LIVE = "Live input cannot be saved. Connect a ";
  const warned = [];
  const devices = { exporting: false, listens: false };
  function useDevice() {
    if (devices.exporting) throw LIVE + "recording instead";
    devices.listens = true;
  }

  const sound = make.sound({ fail, freezeTree, resolve, wall: clocks.wall, useDevice });
  const { makeReaders, channel } = make.helper({ sharing, office, wall: clocks.wall, texture(width, height, data) {
    pictures.grow(data.byteLength);
    return resource({ texture: { format: "r8", width, height } }, data);
  } });
  const reels = { fail, freezeTree, graphics, resolve, useDevice, wall: clocks.wall, place: sound.place, makeReaders };
  const viewer = {
    name: "live", program: programs.live,
    missing: "PipeWire was not found on this computer",
    alone: "Gemma's program for cameras and screens, gemma-live, is missing",
  };
  const film = make.film({ ...reels, program: programs.film }), eyes = make.live({ ...reels, viewer });
  const savers = make.saver({ ...reels, channel, note: clocks.note, trace: error => trace(error), copy, record: (value, key, hear) => sound.record(value, watch.moment.tick, key, hear), program: programs.save });

  function ticksFor(seconds, hz) {
    const ticks = Math.min(Math.max(0, seconds) * hz, 2 ** 52), nearest = Math.round(ticks);
    return ticks > nearest * (1 + 1e-12) ? nearest + 1 : nearest;
  }

  const [RAW, PAST, DRAFT] = ["inputs", "previous", "draft"].map(Symbol);
  const unseen = () => {};
  const namesOf = variadic => freezeTree(Object.fromEntries(Object.entries(variadic).map(([key, { members }]) => [key, [...members]])));
  const under = (values, key, names) => Object.hasOwn(names, key) ? Object.entries(values).filter(([name]) => memberOf(key)(name)) : values[key];
  const abilities = {
    every: {
      get [RAW]() { return this[DRAFT].inputs; },
      get [PAST]() { return this[DRAFT].last; },
      get forward() {
        return input => {
          if (!Object.hasOwn(this[RAW], input)) fail("forward", "unknown input " + input);
          return this[RAW][input];
        };
      },
      get column() { return (input, field, type) => lists.lend(lists.columnOf(this[RAW][input], field, type)); },
      get listen() {
        return value => {
          const { clock } = this[DRAFT];
          if (!clock) fail("listen", "only execute can listen to a sound, and not in the background");
          if (value === null) return null;
          clocks.note();
          return sound.listen(value, clock.tick);
        };
      },
      get realTime() {
        return () => {
          const clock = this[DRAFT].clock ?? {};
          clocks.note();
          return clock.date ??= clock.began == null ? clocks.date() : clock.began + clock.tick * 1000 / clock.simulationHz;
        };
      },
      get openSound() { return sound.open; },
      get openFilm() { return film.open; },
      get openLive() { return eyes.open; },
      get exporting() { return !!(graph.compiled || this[DRAFT].film); },
      get report() {
        return value => {
          const draft = this[DRAFT];
          draft.told = snapshot(value, "report", true);
          draft.report?.(draft.told);
        };
      },
    },
    speaker: {
      get play() { return (sound, device = null) => { (this[DRAFT].played ??= []).push({ sound, device }); }; },
    },
    drives: {
      get drive() {
        return (control, value) => {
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
      get record() { return make => { this[DRAFT].recorded = make; }; },
    },
    answers: {
      get arrived() { return this[DRAFT].came ?? null; },
    },
    background: {
      get signal() { return this[DRAFT].signal; },
      get again() { return !!this[DRAFT].again; },
      get watchFile() {
        return path => {
          if (typeof path !== "string" || !path.trim()) fail("watchFile", "expected the path of a file or a folder");
          const files = this[DRAFT].files ??= new Map(), file = resolve(path);
          if (!files.has(file)) files.set(file, disk.stamp(file));
          return file;
        };
      },
      get againIn() {
        return seconds => {
          if (!(seconds >= 0)) fail("againIn", "expected a number of seconds");
          const draft = this[DRAFT], { film } = draft;
          draft.due = Math.min(draft.due ?? Infinity, film ? film.tick + Math.max(1, ticksFor(seconds, film.hz)) : clocks.now() + 1000 * seconds);
        };
      },
      get warn() {
        return text => {
          if (typeof text !== "string" || !text.trim()) fail("warn", "expected a text");
          if (graph.compiled || this[DRAFT].film) warned.push([watch.node?.id, text]);
        };
      },
    },
    remembers: {
      get changed() { return key => this[PAST] !== null && !sameValue(under(this[PAST].inputs, key, this.names), under(this[RAW], key, this.names)); },
      get rises() { return key => this[PAST]?.inputs[key] === false && this[RAW][key] === true; },
      get saveState() {
        return value => {
          const draft = this[DRAFT];
          draft.state = draft.mould?.copy(value) || snapshot(value, "saveState", true);
        };
      },
    },
    everyTick: {
      get tick() { return this[DRAFT].clock.tick; },
      get delta() { return this[DRAFT].clock.delta; },
      get simulationHz() { return this[DRAFT].clock.simulationHz; },
      get ticksFor() { return seconds => ticksFor(seconds, this.simulationHz); },
      get rest() { return () => { this[DRAFT].rest = true; }; },
      get recordTrace() {
        if (this[DRAFT].quiet) return unseen;
        const scalar = n => Array.isArray(n) ? n.map(scalar) : Number.isFinite(n) || typeof n === "boolean" ? n : null;
        return (input, output) => { this[DRAFT].point = [this.tick / this.simulationHz, scalar(input), scalar(output)]; };
      },
    },
  };

  class Past {
    #raw; #inputs; #outputs;
    constructor(raw, inputs, outputs) {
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

  const wanting = {
    ...Object.fromEntries(["remembers", "everyTick", "speaker", "drives", "saves"].map(flag => [flag, `write ${flag}: true into the node to get it`])),
    ahead: "write ahead with the name of an input into the node to get it", answers: "only a node with connect gets it", background: "only an async execute gets it",
  };
  const lacks = new Map();
  function lacking(def) {
    const flags = Object.keys(wanting).filter(flag => !def[flag]), key = flags.join();
    if (!lacks.has(key)) {
      const all = Object.create(null);
      for (const flag of flags) for (const name of [...Object.keys(abilities[flag]), ...flag === "remembers" ? ["previous"] : []])
        Object.defineProperty(all, name, { get() { fail(name, def.background && barred[flag] || wanting[flag]); } });
      lacks.set(key, all);
    }
    return lacks.get(key);
  }

  function able(base, { remembers, background, speaker, drives, saves, everyTick, answers, ahead }) {
    const able = { every: true, background, speaker, drives, saves, everyTick, answers, ahead, remembers };
    for (const [name, members] of Object.entries(abilities))
      if (able[name]) Object.defineProperties(base, Object.getOwnPropertyDescriptors(members));
    return base;
  }

  function opener(specs, names) {
    const long = new Set(longPorts(specs)), groups = Object.keys(names).filter(key => !names[key].length || names[key].some(name => long.has(name)));
    const keys = [...long.difference(new Set(Object.values(names).flat())), ...groups], kindOf = key => specs[names[key][0]] ?? "any";
    if (!keys.length) return values => values;
    return values => lists.view(values, (value, key) => groups.includes(key) ? value.map(item => hand(kindOf(key), item)) : hand(specs[key], value), keys, key => !tabled(specs[key]));
  }

  function contextOf(def, config, shapes, wants, gives) {
    const { remembers, names } = def, groups = Object.keys(names), long = longPorts(wants).length > 0 || groups.length > 0 || remembers && longPorts(gives).length > 0;
    const bundle = bundler(names), open = opener(wants, names), give = opener(gives, {}), take = values => open(bundle(values));
    const taught = values => open(bundler(Object.fromEntries(groups.map(key => [key, Object.keys(values).filter(memberOf(key))])))(values));
    function Context(inputs, clock, previous, draft) {
      this.inputs = long ? take(inputs) : inputs;
      if (remembers) this.previous = long && previous ? new Past(previous, taught, give) : previous;
      this[DRAFT] = draft;
      draft.clock = clock;
      draft.inputs = inputs;
      draft.last = previous;
    }
    Context.prototype = able(Object.create(lacking(def), Object.getOwnPropertyDescriptors({ config, names, shapes: freezeTree(bundle(shapes)), connected: def.connected })), def);
    return Context;
  }

  function swiftOf(def, config, shapes) {
    const { names } = def, less = lacking(def), base = able(Object.create(less, Object.getOwnPropertyDescriptors({ config, names, shapes: freezeTree(bundler(names)(shapes)), connected: def.connected })), def);
    return (clock, draft) => {
      const context = Object.create(base, { [DRAFT]: { value: draft } }), given = Object.create(less);
      given.inputs = null;
      if (def.remembers) given.previous = null;
      draft.clock = clock;
      for (const name in base) given[name] = context[name];
      return given;
    };
  }

  function standing({ remembers, connected, names }, roles) {
    const needs = name => connected.includes(name) || !roles[name], bare = Object.keys(names).some(key => !names[key].length && !roles[key]);
    return (value, { inputs, last, state }) => value === null && (bare || Object.keys(inputs).some(name => inputs[name] === null && needs(name))) &&
      (!remembers || !!last && sameValue(last.inputs, inputs) && sameValue(last.state, state));
  }

  function runNode({ def, Context, stands }, inputs, outputs, clock, previous = null, draft = {}) {
    let value;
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
      return value.then(value => endRun(def, outputs, value, draft.loose), error => {
        lists.settle();
        throw error;
      });
    draft.rest ||= !!stands?.(value, draft);
    return endRun(def, outputs, value, draft.loose);
  }

  const spoiled = () => fail("inputs", "a node must not change a list that it gets. Change a copy, such as [...list]");

  function endRun(def, outputs, value, loose) {
    if (!lists.settle(def)) spoiled();
    return checkedOutputs(def, outputs, value, loose);
  }

  function localValues(raw, locals, wired) {
    const values = { ...raw };
    for (const [key, value] of Object.entries(locals)) {
      if (!wired.has(key)) values[key] = value;
    }
    return values;
  }

  function resolveValues(step, raw, refused) {
    const values = { ...step.fixed };
    for (let i = 0; i < raw.length; i++) {
      const [name] = step.wires[i], turn = step.turns[name];
      let value = turn ? lists.turn(turn, raw[i]) : raw[i];
      if (value !== null && step.single.has(name)) value = lists.sole(value);
      values[name] = step.parts.has(name) || typeof value !== "object" && !step.unsure.has(name) ? value
        : items.mend(step, name, value, refused);
    }
    return Object.freeze(values);
  }

  function settingsOf(def, config, look) {
    return def.view.length ? Object.freeze({ ...config, ...def.sees({ ...def.look, ...look }) }) : config;
  }

  function regard(step, look) {
    step.settings = settingsOf(step.def, step.config, look);
    step.layout = undefined;
    if (step.displayTimeout) retry(step, "displayTimeout");
    return step;
  }

  function buildPlan(order, changed, previous) {
    const entries = new Map(changed.map(entry => [entry.id, entry]));
    const plan = new Map();
    for (const id of order) {
      const old = previous?.plan.get(id);
      const entry = entries.get(id);
      if (!entry) {
        plan.set(id, old ?? fail(id, "missing plan entry"));
        continue;
      }
      if (!entry.kind) {
        plan.set(id, regard(old ?? fail(id, "missing plan entry"), entry.look));
        continue;
      }
      const { kind, sources, actual: shapes, feedback, unsure = [], single = [], turns = {}, spread = [], doors = [], interface: spec } = entry;
      const { config, variadic } = spec, inputs = mapRecord(spec.inputs, "inputs", wanted), outputs = mapRecord(spec.outputs, "outputs", common);
      const def = { ...definitions.get(kind), names: namesOf(variadic), connected: Object.freeze(Object.keys(sources)) };
      const bindings = Object.keys(inputs).map((name) => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      shut(config, def.hidden);
      freezeTree(shapes);
      const stands = def.everyTick ? standing(def, spec.roles ?? {}) : undefined;
      const self = { def, Context: contextOf(def, config, shapes, inputs, outputs), stands };
      const draws = feedback != null || !!def.remembers, holds = !def.background && (draws ||
        def.delay !== undefined && (Object.hasOwn(sources, def.delay) || spec.locals?.[def.delay] !== 0));
      function run(values, clock, previous, draft) {
        const result = runNode(self, values, outputs, clock, previous, draft);
        if (holds) pictures.hold(result, draws);
        if (def.remembers && draft.state) pictures.hold(draft.state, true);
        return result;
      }

      const calm = !def.background && !def.speaker && !def.drives && !def.saves && !def.connect, stateless = calm && !holds && !def.everyTick && !def.remembers;
      const signature = JSON.stringify([kind, sources, spec, shapes, spread, single, turns]);
      const reusable = old?.signature === signature ? old : undefined;
      const settings = settingsOf(def, config, entry.look);
      const locals = freezeTree(spec.locals ?? {});
      const wired = new Set(def.connected);
      const step = {
        id, kind,
        feedback,
        spread,
        doors,
        wants: inputs,
        labels: spec.labels.inputs,
        roles: spec.roles ?? {},
        bindings,
        wires: bindings.filter(([, from]) => from),
        fixed: localValues(Object.fromEntries(bindings.map(([name]) => [name, null])), locals, wired),
        def,
        swift: calm && def.delay === undefined && spread.length === 1 &&
          !(def.remembers && (Object.keys(variadic).length || longPorts(inputs).some(name => !spread[0].includes(name)))) && swiftOf(def, config, shapes),
        alone: stateless ? run : undefined,
        locals,
        wired,
        parts: new Set(spread.flat()),
        unsure: new Set(unsure),
        single: new Set(single),
        turns,
        seen: Object.create(null),
        delaySource: def.delay === undefined ? undefined : sources[def.delay],
        run,
        stands,
        signature,
        sink: Object.keys(outputs).length === 0 && !def.window || def.saves,
        layout: reusable && sameValue(reusable.settings, settings) && sameValue(reusable.doors, doors) ? reusable.layout : undefined,
        clockTick: reusable?.clockTick,
        timeout: reusable?.timeout,
        displayTimeout: reusable?.displayTimeout,
        past: reusable?.past,
        media: reusable?.media ?? { timed: false, last: null, look: def.preview === old?.def.preview ? old?.media.look : undefined, verdicts: old?.media.verdicts },
        variadic,
        config,
        settings,
        shapes,
        outputs,
        entry,
      };
      if (def.delay !== undefined) step.run = items.later(step, run);
      if (spread.length) step.run = items.spread(step, step.run);
      plan.set(id, step);
    }
    let index = 0;
    for (const step of plan.values()) step.index = index++;
    return plan;
  }

  function excuse(draft, error, clock, ticks = 0) {
    if (error?.passing === "late") {
      draft.passing = { late: true, trouble: error, come: error.come, until: clock?.tick ?? 0 };
      return;
    }
    const text = trace(error);
    if (error?.passing) draft.passing = { error: text, until: clock ? clock.tick + Math.max(ticks, clock.simulationHz / 2) : 0 };
    return text;
  }

  const TRACE_SECONDS = 4;

  const items = make.items({ weaver, lists, rowsOf, empties, mustMatch, sameValue, sizeOf: value => sizeOf(value, true), emptyOutputs, ticksFor, freezeTree, excuse, admit, valued, hand, spoiled, hold: pictures.hold, spot: sound.spot, disk, clocks });

  function evaluate(step, raw, old, clock, strict, state) {
    const refused = [], inputs = resolveValues(step, raw, refused);
    if (step.def.connect && !step.def.answers) {
      const sample = { raw, inputs, value: old?.value ?? emptyOutputs(step.outputs) };
      try {
        if (refused.length) throw refused[0];
        pictures.land(inputs);
        sample.rows = step.spread.length ? items.rows(step, inputs) : [inputs];
      } catch (error) {
        if (strict) throw strictly(step, error);
        sample.error = excuse(sample, error, clock);
      }
      return sample;
    }
    if (step.def.background && !strict && refused.length)
      return { raw, inputs, value: emptyOutputs(step.outputs), error: trace(refused[0]), refused: true };
    const last = () => old ? items.carried(step, old.value, old.inputs, inputs) : emptyOutputs(step.outputs);
    if (step.def.background && !strict)
      return { raw, inputs, value: last(), error: old?.error, job: old?.job ?? { id: step.id } };
    if (step.def.heavy && !strict && !refused.length && sizeOf(inputs, true) >= step.def.heavy)
      return { raw, inputs, value: last(), error: old?.error, job: old?.job ?? { id: step.id }, previous: old?.previous ?? null };
    const start = probe.on ? probe.now() : 0;
    const previous = old?.previous ?? null, spread = step.spread.length > 0, delays = step.def.delay !== undefined;
    const draft = { state: previous?.state ?? null, came: old?.came, drawn: old?.drawn, ticking: state.ticking, rest: false };
    if (spread) draft.fresh = !!(old?.timed || step.media.timed || state.force && !step.def.background);
    if (delays) [draft.waits, draft.full] = [new Map(), state.full];
    const { tick } = clock;
    let timeout;
    if (step.timeout) {
      if (mustWait(step, raw, old, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    enter(step, raw, { clock });
    step.media.last = watch.node;
    if (!step.def.background) sound.enter(step.id);
    clocks.enter(tick, clock.simulationHz);
    try {
      if (refused.length) throw refused[0];
      if (timeout) throw new Retold(timeout.error);
      const value = step.def.background ? wait(step, inputs, clock, draft, previous)
        : Object.freeze(kept(step.run(inputs, clock, previous, draft), old?.value));
      if (strict && draft.passing?.trouble) throw draft.passing.trouble;
      if (strict && draft.fault) throw new Retold(draft.fault);
      if (step.def.saves && !draft.idle) savers.ran(step.id, step.media.last.start);
      let tracePoints = old?.traced === items.picks ? old.tracePoints : undefined;
      if (!strict && draft.point) {
        const points = tracePoints ?? [];
        const left = draft.point[0] - TRACE_SECONDS;
        let first = Math.max(0, points.length - 511);
        while (first + 1 < points.length && points[first + 1][0] <= left) first++;
        tracePoints = points.slice(first);
        tracePoints.push(draft.point);
      }
      const passing = draft.passing ?? (old?.passing?.until > tick ? old.passing : undefined);
      return {
        raw, inputs, value, waits: draft.waits, error: draft.fault ?? passing?.error, passing,
        tick, timed: clocks.leave() || !!draft.timed, due: draft.due, tracePoints, traced: items.picks, told: draft.told, recorded: draft.recorded, played: draft.played, driven: draft.driven, drawn: draft.drawn, rest: draft.rest,
          ...step.def.answers && { came: old?.came, rows: spread ? items.rows(step, inputs) : [inputs] },
        previous: step.def.remembers || spread || delays
          ? Object.freeze({ inputs, outputs: value, config: step.config, state: draft.state }) : null,
      };
    } catch (error) {
      if (strict) throw strictly(step, error);
      const timed = clocks.leave(), text = excuse(draft, error, clock), late = error?.passing === "late";
      return { raw, inputs, previous: error?.passing === "gone" ? null : previous, tick, timed: timeout ? timeout.timed : timed, value: (delays || late) && old ? old.value : emptyOutputs(step.outputs),
        tracePoints: old?.tracePoints, traced: old?.traced, told: late ? old?.told : undefined, error: timeout?.error ?? text, timeout, passing: draft.passing, drawn: old?.drawn };
    } finally {
      if (probe.on) probe.add("execute", step.id, start);
      sound.leave();
      leave(null);
    }
  }

  return {
    enter, leave, each, disable, retry, LIVE, warned, devices, sound, reels, viewer, film, eyes, savers, namesOf, contextOf, runNode, spoiled, localValues,
    resolveValues, regard, buildPlan, excuse, evaluate, items, TRACE_SECONDS, keepLook,
  };
};
