import { isSound } from "./streams.ts";
import { fileFilters, light, plural, sound as soundType, texture } from "../libraries/core/internal.ts";
import type { Kind, Mesh, Picture, Sound, Vector2 } from "../libraries/core/index.ts";
import type { Drawing } from "../libraries/graphics/drawing.ts";
import type { Options, Progress } from "./simulation.ts";
import type { Canvas, Config, Draft, Entry, Fail, FrameRate, Given, Handoff, Kinds, Mode, Order, Outside, Pixels, Plan, RanAt, Results, Sample, Samples, Seen, Shared, Sight, Simulation, Source, State, Step } from "./types.ts";

interface Module { readonly default: Parameters<Kinds["register"]>[1] }
type Compiled = NonNullable<Shared["graph"]["compiled"]>;

export default (given: Given) => {
  "use strict";
  const { lists, watch, defaultHz, clocks, sharing, graphics, Retold, troubleOf, make, mute, calm } = given;
  const graph = {} as Shared["graph"];
  const shared: Shared = {
    ...given, graph, closing: clocks.closing(watch),
    isSound,
    fromRecord: (...given) => media.fromRecord(...given),
    enter: (...frame) => steps.enter(...frame),
    leave: outer => steps.leave(outer),
    locate: stack => cards.locate(stack),
    outside: () => outside,
    wait: (...job) => background.wait(...job),
    retire: key => background.retire(key),
    leaveCopy: id => addresses.leave(id),
  };
  const values = make.values(shared);
  const schemes = make.schemes({ ...given, fail: values.fail, mediaIn: values.mediaIn, picture: value => values.checkedValue(texture(), value, "write") as Picture, sound: value => values.checkedValue(soundType(), value, "write") as Sound });
  const kinds = make.kinds({ ...shared, ...values, onAir: name => radio.type(name) });
  const media = make.media({ ...shared, ...values, ...kinds });
  const steps = make.steps({ ...shared, ...values, ...kinds, ...media });
  const { buffers, mediaIn, trace, strictly, emptyOutputs, portioned, Print, supplied, sameValue, Reading } = values, fail: Fail = values.fail;
  const { definitions, register, declared, print, misfits, resolveOutputs, typeOf, plugged, kindOf } = kinds;
  const { forDisplay, fromCard, lateTexture, lateMesh, fromRecord, columnOf, bufferFor, pixelsAs, pack, unpack, briefly, pictures } = media, { isPicture } = pictures;
  const {
    each, disable, warned, devices, sound, reels, viewer, film, eyes, savers, handing, tools, runNode, resolveValues, buildPlan,
    note, stuckAt, evaluate,
  } = steps;

  function telling(pixels: Pixels) {
    const shades = new Uint32Array(65536), stride = Math.ceil(pixels.length / 160000), count = Math.floor(pixels.length / 4 / stride);
    let most = 0;
    for (let k = 0; k < count; k++) {
      const i = 4 * (k * stride + Math.floor(stride * (k * 0.618034 % 1)));
      const shade = pixels[i] >> 4 << 12 | pixels[i + 1] >> 4 << 8 | pixels[i + 2] >> 4 << 4 | pixels[i + 3] >> 4;
      most = Math.max(most, ++shades[shade]);
    }
    return most <= count * 0.985;
  }

  const exposed = new Map<string, Map<string, Picture | Mesh>>();
  async function withFreshBuffers<T>(evaluate: () => Promise<T>) {
    exposed.clear();
    try {
      return await evaluate();
    } catch (error) {
      exposed.clear();
      throw error;
    }
  }

  function expose(id: string, result: Results) {
    for (const [port, value] of Object.entries(result)) {
      if (!buffers.has(value)) continue;
      let ports = exposed.get(id);
      if (!ports) exposed.set(id, ports = new Map());
      ports.set(port, value);
    }
    return result;
  }

  const usual = calm ? "calm" : "tick";
  pictures.patient(usual);
  function patiently<T>(work: () => T, order: Parameters<typeof pictures.patient>[0] = "still") {
    if (graph.compiled) return work();
    const before = pictures.patient(order);
    try {
      return work();
    } finally {
      pictures.patient(before);
    }
  }

  function inspected(id: string, port: string, read: (handle: Picture | Mesh | undefined) => void) {
    const visit = graph.compiled ? Simulation.checked : each;
    try {
      patiently(() => visit([exposed.get(id)?.get(port)], read));
    } catch (error) {
      const { passing, message } = troubleOf(error);
      throw passing === "late" ? stuckAt((graph.compiled ?? graph.live).plan.get(id), message) : error;
    }
  }

  function orLate<T>(work: () => T) {
    try {
      return work();
    } catch (error) {
      if (troubleOf(error).passing !== "late") throw error;
      return JSON.stringify(trace(error));
    }
  }

  const exported = (): Compiled => graph.compiled ?? fail("compile", "no graph is compiled");

  function picture(ids: readonly string[], wait = false) {
    const { samples, observed = samples } = graph.live.state;
    const handles = ids.flatMap(id => Object.values(observed.get(id)?.value ?? {}))
      .filter(isPicture).filter(handle => pictures.known(handle) !== handle || pictures.shapeOf(handle).format.startsWith("rgba"));
    let view = undefined as Sight | null | undefined;
    each([handles], handles => { view = pictures.portrait(ids.join(), handles, wait, telling); });
    pictures.flush();
    return view ? { json: JSON.stringify([view.width, view.height]), blocks: [view.data] } : JSON.stringify(view === undefined ? "late" : null);
  }

  const poses = new Map<number, ReturnType<typeof pictures.pose>>();
  let posed = 0;
  function pose(id: string, port: string) {
    const { samples, observed = samples } = graph.live.state, handle = observed.get(id)?.value?.[port];
    const late = upstream(graph.live.plan, [id]).values().some(id => observed.get(id)?.late || background.busy(id));
    if (!isPicture(handle)) return JSON.stringify([null, late]);
    const pose = pictures.pose(id, handle);
    poses.set(++posed, pose);
    return JSON.stringify([posed, late || pose.late]);
  }

  function photo(number: number) {
    const pose = poses.get(number);
    if (!pose) return "null";
    poses.delete(number);
    const data = pose.take();
    pictures.flush();
    if (data) {
      const { width, height } = pictures.shapeOf(pose.handle);
      return { json: JSON.stringify([width, height]), blocks: [data] };
    }
    poses.set(number, pose);
    return JSON.stringify("late");
  }

  function hang(id: string, port: string, onto: Canvas, old: unknown) {
    const { samples, observed = samples } = graph.live.state, handle = observed.get(id)?.value?.[port] ?? null;
    if (!isPicture(handle)) return { empty: true };
    pace.shown(graph.live.state.clock.tick);
    if (handle === old) return { handle: null };
    const { hang, pictureOf } = graphics("pass.ts");
    pictures.enlist(pictureOf(handle).desk);
    return { handle, ticket: hang(handle, onto) };
  }

  function sizes() {
    const { samples, observed = samples } = graph.live.state;
    return [...graph.live.plan.keys()].flatMap(id => Object.entries(observed.get(id)?.value ?? {}).flatMap(([port, value]): object[] => {
      if (isPicture(value)) {
        const { width, height, format } = pictures.shapeOf(value);
        return [{ node: id, port, picture: [width, height, format] }];
      }
      if (lists.isTable(value)) return value.length > 1 ? [{ node: id, port, items: value.length }] : [];
      const built = value && typeof value === "object" ? values.about.get(value) : undefined;
      return built && "vertices" in built ? [{ node: id, port, vertices: built.vertices, triangles: Math.floor(built.vertices / 3) }] : [];
    }));
  }

  function faults() {
    const { samples, observed = samples } = graph.live.state;
    return Object.fromEntries([...graph.live.plan.keys()].map(id => [id, observed.get(id)?.error ?? faultOf(id)]).filter(([, fault]) => fault));
  }

  const stepOf = (id: string, asked = id) => graph.live.plan.get(id) ?? fail(asked, "unknown node " + id);

  function upstream(plan: Plan, roots: readonly string[], required?: Map<string, string | undefined>, likely = false) {
    const needed = new Set(roots);
    for (const root of roots) required?.set(root, undefined);
    for (const id of needed) {
      const step = plan.get(id);
      if (step?.host) {
        needed.add(step.host.id);
        if (required && !required.has(step.host.id)) required.set(step.host.id, undefined);
      }
      for (const child of step?.inside ?? []) needed.add(child.id);
      for (const [, from] of step?.wires ?? []) {
        needed.add(from.node);
        if (required && !required.has(from.node)) required.set(from.node, undefined);
      }
      for (const sender of addresses.senders(id, required)) needed.add(sender);
      if (likely) for (const sender of addresses.likely(id, plan.values())) needed.add(sender);
    }
    return needed;
  }

  function traceValues() {
    const { plan, state } = graph.live, samples = state.observed ?? state.samples, time = state.clock.ms;
    const capture = groups.capture(time), runs: Record<string, unknown> = Object.create(null);
    const text = (value: unknown, kind?: Kind) => value === undefined ? undefined : values.summary(value, kind);
    for (const [id, step] of plan) {
      const { entry: { owner = "" }, media: { reads, last }, outputs } = step;
      const remote = groups.away(owner), sample = remote ? undefined : samples.get(id);
      const known = reads.settled && !!sample?.raw && sample.raw === last?.raw && !sample.refused && !sample.timeout;
      const shared = Object.keys(outputs).length > 1;
      const route = !shared && sample?.raw ? sample.route : undefined;
      const taken = sample?.fault ? sample.inputs : sample?.previous?.inputs ?? sample?.inputs;
      let index = 0;
      const inputs = Object.fromEntries(step.bindings.map(([name, wire]) => {
        const key = step.asked[name], grouped = key !== name;
        const forwarded = route !== undefined && step.asked[route] === key;
        const usage = !known ? "possible" : !reads.current(key) ? "unused" : "read";
        const read = forwarded ? name === route ? "read" : "unused" : usage === "read" && (grouped || shared) ? "possible" : usage;
        const current = read === "unused", value = (current ? sample?.inputs : taken)?.[name];
        const hand = !wire && Object.hasOwn(step.locals, name) && !sameValue(step.config[name], step.slots[name]?.value);
        if (!wire) return [name, { read, value: text(value, step.wants[name]), source: hand ? "hand" : "default" }];
        const path = capture.crossings.get(wire), raw = (current ? sample?.now ?? sample?.raw : sample?.raw)?.[index++];
        const via = path && Object.fromEntries(path.entries().map(([group, sent]) => [group, { ...sent, value: text(sent.value) }]));
        const source = plan.get(wire.node)?.entry.owner ?? "";
        const latest = groups.away(source) ? capture.received(wire.node, wire.port) : samples.get(wire.node)?.value[wire.port];
        const held = !wire.late && (path?.get(owner)?.held ?? (raw !== undefined && latest !== undefined && !sameValue(raw, latest)));
        return [name, { read, value: text(value, step.wants[name]), source: "cable", raw: text(raw), held, via }];
      }));
      const senders = radio.senders(sample?.files);
      const earlier = !!senders.length && radio.earlier(sample?.files);
      const age = capture.age(owner);
      const transmission = remote ? text(capture.transmission(owner, id)) : undefined;
      const shown = Object.fromEntries(Object.entries(outputs).map(([port, kind]) => {
        const value = remote ? capture.received(id, port) : sample?.value[port];
        return [port, { value: text(value, kind), age }];
      }));
      const error = (sample?.error ?? faultOf(id))?.split("\n")[0].slice(0, 160).toWellFormed();
      runs[id] = { inputs, outputs: shown, route, remote, senders, earlier, age, transmission, error };
    }
    return JSON.stringify({ time, runs });
  }

  function feeds(id: string, port: string) {
    const { samples, observed = samples } = graph.live.state;
    stepOf(id, "feeds");
    const needed = upstream(graph.live.plan, [id], undefined, true);
    let seconds: number | null = null;
    for (const id of needed) {
      const step = graph.live.plan.get(id);
      if (!step) continue;
      const { outputs, shapes } = step, { value, inputs } = observed.get(id) ?? {};
      const span = outputs.duration ? value?.duration : shapes.duration && inputs?.duration;
      if (typeof span === "number" && span > 0 && span < Infinity) seconds = Math.max(seconds ?? 0, span);
    }
    const shown = observed.get(id)?.value?.[port], { width, height } = isPicture(shown) ? pictures.shapeOf(shown) : { width: 0, height: 0 };
    return JSON.stringify({ seconds, side: Math.max(width, height), nodes: [...needed] });
  }

  const Simulation = make.simulation({
    isPicture, failedIn: pictures.failedIn, evaluate, stuckAt, resolveValues, sameValue, emptyOutputs, portioned, each, before: step => radio.before(step), away: ({ entry: { owner } }) => !graph.compiled && groups.away(owner), arrange: (steps, tick) => addresses.arrange(steps, tick), stale: files => radio.stale(files), behind: (step, files) => radio.behind(step, files), outdated: files => addresses.outdated(files), tidy, troubleOf, clocks, watch, Retold,
    live: () => graph.live.plan, waiting: () => background.running(), loading: () => film.loading() || sound.loading(), reading: () => sound.loading() ? sound.reading() : film.reading(),
    detached(id, maker, message) {
      if (graph.compiled?.required?.has(id) ?? true) return false;
      warned.push([maker, message]);
      return true;
    },
    begin(clock, scope, ...seen) {
      watch.moment = clock;
      if (graph.compiled) savers.frame(clock.ms, mute, filmRate, !!graph.compiled.shutter);
      if (mode !== "live") addresses.refresh();
      else if (scope === undefined && seen.length) wake(addresses.turn(clock.tick), ...seen);
    },
  });
  function tidy(sim: Pick<Simulation, "plan">, state: State, waits = false) {
    const sims = [{ plan: sim.plan, state }, ...groups.drafts(), ...[graph.live, graph.compiled, pending?.draft].filter(sim => !!sim)];
    pictures.tidy(sims, () => [...grabbedStarts(), ...groups.held(), ...exposed.values().flatMap(ports => ports.values()), ...savers.holds(), ...radio.holds(), ...poses.values().map(({ handle }) => handle)], waits);
  }

  let mode: Mode = "live";
  function inMode<T>(own: Mode, work: () => T) {
    const before = mode;
    mode = own;
    try {
      return work();
    } finally {
      mode = before;
    }
  }

  const required = (id: string) => !id || (graph.compiled?.required?.has(id) ?? true);

  function together(error: string, kept: string) {
    const [message, ...frames] = error.split("\n    at ");
    return new Retold([message.replace(/\.?$/, ". ") + kept, ...frames].join("\n    at "));
  }

  function blame(failures: [string, string][] = [], recovering = false) {
    const files = savers.faults();
    if (!recovering) failures.push(...files);
    failures.push(...addresses.close());
    const index = (id: string) => graph.compiled?.plan.get(id)?.index ?? -1;
    failures.sort(([a], [b]) => index(a) - index(b));
    const fatal = [];
    for (const [id, fault] of failures) {
      if (required(id)) fatal.push(trace(strictly({ id }, fault)));
      else warned.push([id, fault]);
    }
    if (recovering && files.length) {
      const kept = files.map(([, message]) => message).join(" ");
      throw fatal.length ? together(fatal.join("\n"), kept) : new Retold(kept);
    }
    if (fatal.length) throw new Retold(fatal.join("\n"));
  }

  async function record(sim: Compiled, failures: [string, string][] = [], whole?: boolean) {
    for (;;) {
      if (watch.ending?.()) throw new Retold("This was stopped.");
      wake(savers.news(), sim.state.samples);
      if (savers.flush(ranAt(sim))) pictures.flush();
      if (!savers.pending()) {
        if (!savers.ready()) break;
        failures.push(...addresses.close());
        if (failures.length) savers.interrupt(id => {
          const needed = upstream(sim.plan, [id]);
          return failures.some(([by]) => needed.has(by));
        });
        savers.publish(whole !== false);
      }
      watch.beat();
      await Bun.sleep(1);
    }
    blame(failures, whole === false);
  }

  async function closeFilm(whole = false) {
    const sim = exported();
    savers.play(false);
    const [failures] = await Promise.all([background.complete(), savers.drain(pictures.flush, "prepare")]);
    await record(sim, failures, whole);
  }

  async function shutdown() {
    inspect?.clear();
    doors.close();
    addresses.cancelRequests();
    sound.reset();
    const closing = await Promise.allSettled([savers.end(pictures.flush), background.complete()]);
    for (const result of closing) if (result.status === "rejected") throw result.reason;
  }

  let saved: { id: string; file: string | null } | undefined;
  async function finishFilm(whole: boolean) {
    const { selected } = exported();
    await closeFilm(whole);
    if (selected) saved = { id: selected, file: savers.saved(selected) };
    for (const [id, flag] of printed) if (Atomics.load(flag, 0)) warned.push([id, overflow]);
    return JSON.stringify(warned.splice(0));
  }

  function exposure(sim: Compiled, state: State, source: Source, center: Picture, steps: Step[]) {
    const { width, height } = center;
    let sum: Float32Array | undefined, count = 0;
    for (const clock of sim.shutter!(state.clock)) {
      if (watch.ending?.()) throw new Retold("This was stopped.");
      const handle = clock === state.clock ? center : sim.photograph(steps, state, clock, source);
      if (!isPicture(handle) || width !== handle.width || height !== handle.height) return center;
      if (!sum && handle === center) {
        count++;
        continue;
      }
      if (!sum) {
        sum = new Float32Array(4 * width * height);
        if (count) {
          const still = pictures.read(center, "rgba16f");
          for (let i = 0; i < sum.length; i++) sum[i] = still[i] * count;
        }
      }
      const pixels = pictures.read(handle, "rgba16f");
      for (let i = 0; i < sum.length; i++) sum[i] += pixels[i];
      count++;
      tidy(sim, state, true);
    }
    if (!sum) return center;
    const data = new Float16Array(sum.length);
    for (let i = 0; i < sum.length; i++) data[i] = sum[i] / count;
    return media.resource({ texture: { width, height, format: "rgba16f" } }, data);
  }

  function compile(order: readonly string[], entries: readonly Entry[], rate: FrameRate) {
    const hz = rate[0] / rate[1];
    radio.reset();
    graph.compiled = new Simulation(buildPlan(order, entries), hz, undefined, rate);
    saved = undefined;
    const saves = graph.compiled.steps.some(step => step.def.saves);
    warned.length = 0;
    printed.clear();
    pictures.patient("export");
    film.patient(true);
    sound.reset();
    let copies: Step[] | undefined, subject: Source | undefined;
    let picture: Picture | null | undefined;
    return (time: number | null) => finish(frames(time));
    function* frames(time: number | null) {
      exposed.clear();
      let sim = exported();
      const { wanted } = sim;
      const rewound = time !== null && sim.target(time, "exact") < sim.state.clock.tick;
      if (rewound) {
        yield closeFilm();
        savers.clear();
        addresses.clear();
        sound.reset();
        if (sim.selected) savers.select(sim.selected);
        const next = new Simulation(buildPlan(order, entries), hz, undefined, rate);
        graph.compiled = sim = Object.assign(next, { selected: sim.selected, wanted, required: sim.required, shutter: sim.shutter, rate: sim.rate, lastTick: sim.lastTick });
        copies = undefined;
      }
      for (;;) {
        let batch;
        try {
          if (saves) yield record(sim);
          radio.released.clear();
          batch = yield* sim.advance(time, { strict: true, limit: 1, mode: "exact" });
          const { samples } = batch.state;
          if (saves && samples.values().some(sample => sample.fault)) {
            savers.interrupt(id => upstream(sim.plan, [id]).values().some(by => samples.get(by)?.fault));
          }
          if (wanted) {
            const needed = new Map<string, string | undefined>();
            upstream(sim.plan, [wanted.node], needed);
            for (const [id, fault] of needed) {
              const error = fault ?? batch.state.samples.get(id)?.fault;
              if (error && !sim.required?.has(id)) throw strictly({ id }, new Retold(error));
            }
          }
          blame();
        } finally {
          const ran = ranAt(sim);
          film.flush(ran);
          sound.flush(ran);
        }
        const { state, progress } = batch;
        if (sim.shutter && progress.steps && wanted && (sim.selected || progress.reached)) {
          const source = sim.selected ? sim.plan.get(sim.selected)?.entry.sources.image : wanted;
          const photograph = (center: Picture | null) => {
            if (!center || !source || source.late) return center;
            const timed = (id: string) => state.samples.get(id)?.timed && !sim.plan.get(id)?.media.holds;
            if (!copies || source !== subject) {
              const needed = upstream(sim.plan, [source.node]);
              if (!needed.values().some(timed)) return center;
              const safe = (step: Step) => step.calm && !step.def.ahead && !step.media.remembers && !step.media.holds && !state.samples.get(step.id)?.files?.size;
              copies = sim.steps.filter(step => needed.has(step.id) && safe(step) && (!step.inside || step.inside.every(safe)));
              subject = source;
            }
            if (!copies.some(({ id }) => timed(id))) return center;
            return exposure(sim, state, source, center, copies);
          };
          if (sim.selected) savers.expose(sim.selected, photograph);
          else {
            const value = state.samples.get(wanted.node)?.value[wanted.port];
            picture = isPicture(value) ? photograph(value) : undefined;
          }
        }
        if (progress.reached) {
          const values: Record<string, unknown> = Object.create(null);
          for (const [id, { value }] of state.observed ?? state.samples)
            if (!wanted) values[id] = briefly(expose(id, value));
            else if (wanted.node === id) {
              values[id] = briefly(expose(id, { [wanted.port]: picture ?? value[wanted.port] }));
            }
          sim.state = state;
          return JSON.stringify({ values, warned: warned.splice(0) });
        }
        sim.state = state;
      }
    }
  }

  async function finish<T>(work: Generator<unknown, T>, mode: Mode = "exact") {
    try {
      for (;;) {
        const next = inMode(mode, () => work.next());
        if (next.done) return next.value;
        if (next.value instanceof Promise) await next.value;
        else if (!background.running()) {
          if (watch.ending?.()) throw new Retold("This was stopped.");
          watch.beat();
          await Bun.sleep(1);
        }
        while (background.running()) {
          const failed = background.failure();
          if (failed) {
            const cause = failed.draft.dependency;
            throw strictly(failed.step, new Retold(cause?.message ?? failed.reply!.error ?? failed.reply!.fault!, cause?.by));
          }
          if (watch.ending?.()) {
            background.sync();
            throw new Retold("This was stopped.");
          }
          watch.beat();
          addresses.gather();
          await Bun.sleep(1);
        }
      }
    } catch (error) {
      if (mode === "exact" && graph.compiled && !watch.ending?.()) {
        try { await closeFilm(); }
        catch (cleanup) { error = together(trace(error), trace(cleanup)); }
      } else if (mode === "exact") background.sync();
      work.return(undefined as T);
      return orLate(() => { throw error; });
    }
  }

  const isAlwaysTheSame = (step: Step | undefined, { timed, files }: Partial<Sample>) =>
    !step || !step.held.length && !step.media.remembers && !timed && !addresses.changes(files);

  function recordings() {
    const { plan, state: { samples, observed = samples } } = exported(), seenOf = (id: string): Partial<Sample> => observed.get(id) ?? {};
    return plan.values().filter(({ def, wired }) => !!def.ahead && wired.has(def.ahead)).map(({ id, def, wires }) => {
      const failed = new Map<string, string | undefined>();
      const behind = upstream(plan, wires.filter(([port]) => port !== def.ahead).map(([, from]) => from.node), failed, true);
      for (const from of [...behind, id]) {
        const fault = failed.get(from) ?? seenOf(from).fault;
        if (fault) return [id, from, fault];
      }
      const moves = [...behind].find(id => !isAlwaysTheSame(plan.get(id), seenOf(id)));
      return [id, seenOf(id).recorded ? moves ?? null : id, null];
    }).toArray();
  }

  function exportOnly(wanted: Source | null, fps: FrameRate) {
    filmRate = fps;
    const sim = exported();
    sim.wanted = wanted ?? undefined;
    sim.required = upstream(sim.plan, wanted ? [wanted.node] : []);
  }

  const known = (kind: string) => definitions.get(kind) ?? fail(kind, "unknown node kind");

  function standalone(kind: string, config: Config, given: Results, draft?: Draft, clock = clocks.fixed(0, defaultHz)) {
    const def = known(kind), cables = Object.keys(given);
    const now = declared(def, config, cables);
    const { slots, order, unused, locals, wants, facts: { types, def: { names } } } = now, connected = Object.freeze(cables.filter(name => Object.hasOwn(types, name)));
    const inputs = Object.fromEntries(order.filter(name => !unused.includes(name)).map(name => [name, connected.includes(name) ? supplied(slots[name].port ?? slots[name].kind, given[name], name) : locals[name]]));
    const { outputs, outputGroups } = resolveOutputs(def);
    const instance = { ...def, ...now.local.mode, names, connected, local: now.local, outlets: outputGroups };
    const media: Step["media"] = { reads: new Reading(order), remembers: true, last: null };
    const runner = { id: kind, def: instance, config: now.config, slots, wants, outputs, media, hands: handing({ def: instance, wants, media }) };
    const facts: Pick<Step, "id" | "kind" | "types" | "def" | "wired" | "slots" | "outputs" | "config" | "wants" | "media"> =
      { ...runner, kind, types, wired: new Set(connected) };
    if (instance.background) return clocks.isolate(watch, clock, async () => {
      const job = draft ?? { film: clock };
      steps.enter(facts as Step, undefined, { clock, draft: job });
      try { return await runNode(runner, inputs, null, job); }
      finally { await steps.endTurn(job); steps.leave(null); }
    });
    steps.enter(facts as Step, undefined, { clock });
    clocks.enter(clock);
    return runNode(runner, inputs, null, draft);
  }

  const overflow = "Some light was cut off at the limit of 65,504. Lower it before this step.";
  const limits = new WeakMap<object, Int32Array>(), printed = new Map<string, Int32Array>();
  let clipping: Int32Array | undefined;
  function lightLimit(): readonly [Int32Array, Int32Array?] {
    const frame = watch.node, last = frame?.step.media.last ?? frame;
    const mark = () => new Int32Array(new SharedArrayBuffer(4));
    if (!last) return [mark()];
    if (graph.compiled) {
      const flag = printed.get(last.id) ?? mark();
      printed.set(last.id, flag);
      return [flag];
    }
    const flag = limits.get(last) ?? mark();
    limits.set(last, flag);
    return [flag, clipping ??= mark()];
  }

  function readWarnings() {
    if (!clipping || !Atomics.load(clipping, 0)) return false;
    Atomics.store(clipping, 0, 0);
    const { plan, state } = graph.live;
    if (state.changed) for (const id of plan.keys()) if (clipped(id)) state.changed.add(id);
    return true;
  }

  function clipped(id: string) {
    const frame = graph.live.plan.get(id)?.media.last, flag = frame && limits.get(frame);
    return flag && Atomics.load(flag, 0) ? overflow : null;
  }

  function faultOf(id: string) {
    return pages.fault(id) ?? cameras.fault(id) ?? savers.fault(id) ?? groups.fault(id) ?? radio.fault(id) ?? addresses.fault(id) ?? clipped(id);
  }

  const ranAt = ({ plan }: Pick<Simulation, "plan">): RanAt => id => {
    const step = plan.get(id) ?? plan.values().find(step => step.claims?.has(id));
    return step && (step.media.last?.start ?? 0);
  };

  const keep = () => {
    if (savers.flush(ranAt(graph.live))) pictures.flush();
  };

  interface Press { readonly changes: Map<string, { before: Config; step: Step }>; readonly hand?: boolean; again?: string; readonly play?: number }
  const presses: Press[] = [];
  let pressed: string | undefined, action: string | undefined;
  let runOnPress = false;

  function again(id: string, retry = false) {
    const step = graph.live.plan.get(id);
    if (!step || groups.away(step.entry.owner)) return;
    const last = presses.at(-1);
    if (last && (retry || !last.hand) && !last.again && last.changes.has(id)) last.again = id;
    else presses.push({ again: id, changes: new Map() });
    if (!retry) revive([id]);
  }

  function editedPress(id: string, before: Plan, plan: Plan) {
    const old = before.get(id), now = plan.get(id);
    if (!old || !now || old.def.request !== now.def.request || old.entry.owner !== now.entry.owner) return true;
    const keys = old.def.plays;
    if (typeof keys === "boolean") return false;
    const sources = new Set<string>();
    for (const name of keys) {
      const from = old.entry.sources[name];
      if (!sameValue(from, now.entry.sources[name]) || !sameValue(old.values[name], now.values[name])) return true;
      if (from) sources.add(from.node);
    }
    for (const source of sources) {
      if (source === id) continue;
      const was = before.get(source), next = plan.get(source);
      if (!was || !next || was.def.request !== next.def.request || was.entry.owner !== next.entry.owner ||
        !sameValue(was.values, next.values) || !sameValue(was.entry.sources, next.entry.sources)) return true;
      for (const [, wire] of was.wires) sources.add(wire.node);
    }
    return false;
  }

  function changedByHand(before: Plan | undefined, plan: Plan, entries: readonly Entry[], away: ReadonlySet<string>) {
    if (!before) presses.length = 0;
    else {
      const gone = (id: string) => !plan.has(id) || away.has(plan.get(id)?.entry.owner ?? "") || before.get(id)?.entry.owner !== plan.get(id)?.entry.owner || before.get(id)?.def.request !== plan.get(id)?.def.request;
      for (let i = presses.length - 1; i >= 0; i--) {
        const press = presses[i];
        for (const id of press.changes.keys()) if (gone(id)) press.changes.delete(id);
        if (press.again && (gone(press.again) || press.play !== undefined && editedPress(press.again, before, plan))) press.again = undefined;
        if (!press.again && !press.changes.size) presses.splice(i, 1);
      }
      const changes: Press["changes"] = new Map();
      for (const { id } of entries) {
        const was = before.get(id), next = plan.get(id);
        if (!was || !next || was === next || gone(id)) continue;
        const keys = Object.keys(next.values).filter(key => (id === action || typeof next.values[key] === "boolean") && !sameValue(next.values[key], was.values[key]));
        if (keys.length) changes.set(id, { before: Object.fromEntries(keys.map(key => [key, was.values[key]])), step: next });
      }
      if (changes.size) presses.push({ changes, hand: !!action || waiting(), again: runOnPress && action && changes.has(action) ? action : undefined });
    }
    action = undefined;
    runOnPress = false;
  }

  function memories(nodes: readonly string[]) {
    const result = lists.dictionary<Handoff>();
    for (const id of nodes) {
      const step = graph.live.plan.get(id);
      if (!step || groups.away(step.entry.owner)) continue;
      const notes = addresses.notes(id);
      if (notes.length) result[id] = { kind: step.entry.kind, notes };
    }
    return JSON.stringify(result);
  }

  function parted(prior: Simulation, entries: readonly Entry[], away: ReadonlySet<string>) {
    if (!away.size && !groups.parted()) return entries;
    const own = new Map(entries.map(entry => [entry.id, entry]));
    const moved = prior.steps.filter(({ id, entry }) => groups.away(entry.owner) !== away.has((own.get(id) ?? entry).owner ?? ""));
    if (!moved.length) return entries;
    for (const step of moved) {
      const { id, entry } = step;
      steps.detach(step);
      if (!own.has(id)) own.set(id, { ...entry, signature: undefined });
      prior.plan.delete(id);
      addresses.leave(id);
    }
    background.sync(prior.plan);
    return [...own.values()];
  }

  function installPress(step: Step, restore = false) {
    const { local, create } = step.def;
    if (!local) return;
    const install = () => { create({ ...step.entry.interface.values, ...local.args }, local, step.values); };
    if (!local.running) install();
    else if (restore) local.install ??= install;
  }

  function admit(press: Press, { plan }: Simulation) {
    const admitted: Plan = new Map();
    for (const [id, { step }] of press.changes) if (plan.has(id)) {
      installPress(step);
      admitted.set(id, step);
    }
    const earlier = new Map<string, Record<string, unknown>>();
    for (const press of presses) for (const [id, { before }] of press.changes) {
      if (admitted.has(id)) continue;
      const edits = earlier.get(id) ?? {};
      for (const key in before) if (!Object.hasOwn(edits, key)) edits[key] = before[key];
      earlier.set(id, edits);
    }
    for (const [id, values] of earlier) {
      const step = plan.get(id), next = step && cards.withEdits(step, values);
      if (next && next !== step) admitted.set(id, next);
    }
    return admitted;
  }

  function takePress(plan: Plan) {
    for (const [i, press] of presses.entries()) {
      const changes = new Map([...press.changes].filter(([id]) => plan.has(id)));
      const again = press.again && plan.has(press.again) ? press.again : undefined;
      if (!changes.size && !again) continue;
      for (const id of changes.keys()) press.changes.delete(id);
      if (again) press.again = undefined;
      if (!press.changes.size && !press.again) presses.splice(i, 1);
      return { changes, again, play: press.play };
    }
  }

  function start(live: Simulation, time: number | null, options: Options) {
    const before = graph.live.plan;
    const tick = live.target(time, options.mode) > live.state.clock.tick;
    const press = tick ? takePress(live.plan) : undefined, requested = press?.again;
    if (press) {
      const admitted = admit(press, live);
      if (requested) admitted.set(requested, admitted.get(requested) ?? live.plan.get(requested)!);
      const play = requested && press.play !== undefined ? { id: requested, value: press.play } : undefined;
      options = { ...options, admitted, play, limit: 1 };
    }
    function done() {
      if (requested && graph.live.plan.has(requested) && (live.state.retry?.has(requested) || press?.play !== undefined && live.state.samples.get(requested)?.late)) {
        if (press?.play === undefined) again(requested, true);
        else if (before === graph.live.plan || !editedPress(requested, before, graph.live.plan)) presses.unshift(press);
      }
      if (options.admitted) {
        const restored = [...options.admitted].filter(([id, step]) => step !== live.plan.get(id));
        for (const [id, step] of restored) {
          const now = live.plan.get(id);
          if (now && now.def.local === step.def.local) installPress(now, true);
        }
        if (restored.length) revive(restored.map(([id]) => id));
      }
    }
    return { work: live.advance(time, options), done, again: requested };
  }

  const ferry = make.ferry({ ...given, pack, unpack, sameValue });
  let announced = false;
  const changed = (id: string) => graph.live.state.changed?.add(id);
  function announce(id: string) {
    changed(id);
    announced = true;
  }
  const groups = make.groups({
    Simulation, clocks, ferry, watch, sameValue, emptyOutputs, announce, live: () => graph.live, radio: () => radio, subscriptions: plan => addresses.subscriptions(plan), start,
    audio: (group, clock, origin) => addresses.samples.finish(group, clock, origin),
    pressing(id) { pressed = id; }, waiting: id => background.running(id),
  });
  const waiting = () => !!pending || groups.pending();

  function pollNews() {
    const news = sound.news().union(film.news()).union(eyes.news(addresses.changed)).union(savers.news()).union(addresses.news());
    if (news.size) revive(news);
  }

  function* advance(time: number | null, options: Options) {
    pollNews();
    const live = graph.live;
    if (time === null && options.mode === "exact" && groups.enabled()) {
      wake(addresses.turn(live.state.clock.tick + 1), live.state.samples);
      let progress = groups.play(null, options, false);
      while (groups.pending()) {
        yield groups.drafts().find(draft => draft.state.held);
        progress = groups.play(null, options, true);
      }
      return flush(progress, graph.live.steps);
    }
    const job = start(live, time, options);
    pressed = job.again;
    const batch = yield* job.work, { state, progress } = batch;
    pressed = undefined;
    live.state = state;
    if (options.seek && progress.reached && groups.enabled()) groups.install(true);
    if (live !== graph.live) {
      inspect?.clear();
      graph.live = new Simulation(graph.live.plan, graph.live.hz, live);
      progress.io_changed = true;
      progress.look = 0;
    }
    job.done();
    if (progress.steps && addresses.samples.finish("", state.clock, 0)) progress.next ??= clocks.position(state.clock, 1);
    return flush(progress, batch.steps);
  }

  let owed = 0;
  function flush(progress: Progress, steps: readonly Step[]) {
    if (!workedOut()) progress.look = 0;
    for (const reels of [film, eyes, sound]) reels.flush(ranAt(graph.live));
    addresses.flush(ranAt(graph.live));
    const look = addresses.poll(), opening = sound.opening() + film.waiting() + addresses.busy() + (graph.live.portrait ? 0 : savers.busy());
    keep();
    if (learned) graph.live.state.changed = undefined;
    if (readWarnings() || learned || announced) progress.io_changed = true;
    learned = announced = false;
    if (opening || eyes.runs()) {
      progress.running = (progress.running ?? 0) + opening;
      progress.next ??= clocks.position(graph.live.state.clock, 1);
    }
    if (look !== undefined) progress.look = Math.max(0, Math.min(progress.look ?? Infinity, look / 1000));
    if (presses.length || addresses.stirs()) {
      progress.tick_input = true;
      progress.next ??= clocks.position(graph.live.state.clock, 1);
    }
    if (devices.listens) progress.tick_input = true;
    const before = owed;
    owed = graph.live.owes(steps);
    if (owed) progress.look = 0.016;
    if (owed < before) progress.io_changed = true;
    if (progress.reached && progress.next == null) pace.rest();
    doors.soon();
    return progress;
  }

  function workedOut() {
    const { clock: { tick }, edited, observed } = graph.live.state;
    return tick < 0 || !edited || !!observed;
  }

  const noticed = () => {
    graph.live.state.changed = undefined;
    learned = true;
  };
  const pace = make.pace(clocks.wall);
  let filmRate: FrameRate = [60, 1];
  const doors = make.doors({ clocks, trace, troubleOf, ready: workedOut, shown() { pace.shown(graph.live.state.clock.tick); }, news: noticed, fitted(image, size, fit = graphics("resize.ts").whole) {
    const picture = fit(image, size);
    if (!isPicture(picture)) fail("fit", "expected a picture");
    const remote = graphics("pass.ts").pictureOf(picture);
    pictures.enlist(remote.desk);
    return remote;
  }, flush() {
    pictures.flush();
    tidy(graph.live, graph.live.state);
  } });
  function pictureMissing(id: string, met = new Set<string>()): boolean {
    if (met.has(id)) return false;
    met.add(id);
    const { observed, samples } = graph.live.state, sample = (observed ?? samples).get(id);
    return !!(sample?.late || sample?.error || sample?.passing || faultOf(id)) ||
      !!graph.live.plan.get(id)?.wires.some(([, from]) => (observed ?? samples).get(from.node)?.value?.[from.port] === undefined && pictureMissing(from.node, met));
  }

  const pages = make.pages({ sharing, doors, seen: (name, id) => addresses.shown(name) ?? (id && !pictureMissing(id) ? { image: null } : undefined), changed(ids) {
    for (const id of ids) addresses.lost(id);
    revive(ids);
    graph.live.watch(ids);
  } });
  const cameras = make.cameras({ ...reels, viewer, sameValue, seen: name => addresses.shown(name), ids: () => addresses.cameras(), news: noticed, doors });


  function sentBy() {
    const ids = [...addresses.sent(), ...cameras.sent().map(addresses.sender).filter(id => id !== undefined)];
    return ids.length ? ids : undefined;
  }

  const about = () => ({ drew: drew(), published: radio.publish(), broadcasts: radio.announce(), watched: addresses.lines(), presents: addresses.presents(), sent: sentBy(), taken: savers.taken(ranAt(graph.live)), asked: addresses.asked(), said: addresses.said() });

  function deliver(progress: object) {
    const { gifts, blocks } = ferry.take();
    return addresses.samples.deliver({ ...progress, ...ferry.owes() && { look: 0.004 }, sound_delays: groups.soundDelays(), gifts, ...about() }, blocks);
  }

  interface Pending { poll(): ReturnType<typeof addresses.samples.deliver>; late?: string; draft?: Pick<Simulation, "plan" | "state"> }
  let pending: Pending | undefined;

  function turn(time: number | null, options: Options = {}, slice = 0) {
    if (pending) {
      if (pending.late !== undefined) {
        const { clock } = graph.live.state;
        if (time !== null && graph.live.target(time, options.mode) === clock.tick)
          return JSON.stringify({ held: null, reached: true, tick: clock.tick, time: clocks.position(clock), next: clocks.position(clock, 1), steps: 0, ...about() });
        pending.late = undefined;
      }
      return orLate(pending.poll);
    }
    const { mode = "live", hold } = options, order = mode === "live" ? hold || !addresses.playing ? "calm" : "tick" : hold ? "held" : "still";
    if (mode === "live" && (groups.enabled() && options.mode || groups.pending())) {
      return orLate(() => inMode("live", () => patiently(() => {
        exposed.clear();
        addresses.poll();
        pollNews();
        const { clock } = graph.live.state;
        const at = time ?? clocks.position(clock);
        if (clock.tick < 0 || at > clocks.position(clock)) wake(addresses.turn(clock.tick + 1), graph.live.state.samples);
        const progress = groups.play(at, { ...options, mode: "live", limit: 1 }, options.mode !== "live");
        const live = graph.live;
        progress.io_changed ||= background.reported();
        return deliver({ ...flush(progress, live.steps), pending: groups.pending(), separate: true });
      }, order)));
    }
    const work = ticks(time, options, slice), active: Pending = { poll };
    function poll() {
      if (pending) learned = true;
      pending = undefined;
      if (mode === "live") addresses.poll(); else addresses.gather();
      if (!background.running()) {
        const next = inMode(mode, () => patiently(() => work.next(), order));
        if (next.done) return next.value;
        active.draft = next.value || undefined;
        active.late = active.draft?.state.held?.message;
      }
      pending = active;
      if (active.late !== undefined) throw { message: active.late, passing: "late" };
      const { tick } = graph.live.state.clock, { busy } = graph.live;
      const portrait = mode === "rehearsal" && busy && background.job(busy)?.report;
      return deliver({ pending: true, held: null, reached: false, tick: tick < 0 ? null : tick, time: clocks.position(graph.live.state.clock), steps: 0, running: portrait ? 0 : 1, io_changed: background.reported(), look: 0.008 });
    }
    return orLate(poll);
  }

  function* ticks(time: number | null, options: Options, slice: number) {
    exposed.clear();
    const end = clocks.wall() + slice, exact = options.mode === "exact";
    let steps = 0, io_changed = false;
    while (groups.pending()) {
      inMode("live", () => groups.play(clocks.position(graph.live.state.clock), { mode: "live", limit: 1 }, true));
      if (groups.pending()) yield;
    }
    while (exact && addresses.pending()) yield;
    for (;;) {
      const progress = yield* advance(time, steps && !slice && options.limit ? { ...options, limit: options.limit - steps } : options);
      steps += progress.steps;
      io_changed ||= !!progress.io_changed;
      if ((!slice ? !progress.steps || steps >= (options.limit ?? 1) : clocks.wall() >= end) || progress.reached || options.mode === "rehearsal" && progress.running) {
        while (exact && addresses.pending()) yield;
        return deliver({ ...progress, steps, io_changed });
      }
    }
  }

  function wake(ids: Iterable<string>, ...seen: readonly (Samples | undefined)[]) {
    for (const child of ids) {
      const id = graph.live.plan.get(child)?.host?.id ?? child;
      groups.wake(id);
      for (const samples of seen) {
        const sample = samples?.get(id);
        if (sample) samples?.set(id, { ...sample, raw: undefined, timed: 1 });
      }
    }
  }

  function revive(ids: Iterable<string>) {
    const { state } = graph.live, samples = new Map(state.samples), previews = new Map(state.observed ?? state.previews ?? samples);
    wake(ids, samples, previews);
    graph.live.state = { ...state, samples, observed: undefined, previews, edited: true };
    learned = true;
  }

  const radio = make.radio({ ...values, changed: announce, watch, clocks, using: given.using, plan: () => graph.live.plan });
  const addresses = make.addresses({ ...given, closing: shared.closing, fail, schemes, radio, pack, unpack, mode: () => watch.node?.draft?.errand?.mode ?? (mute ? "rehearsal" : mode), news: noticed, announce, note, place: reels.place, eyes, monitor: pages.monitor, useDevice: reels.useDevice, trouble: name => cameras.fault(name) ?? pages.fault(name), again: id => background.again(id) });
  const { outside } = addresses;
  const background = make.background({
    changed, plan: () => graph.live.plan, addresses, clocks, sameValue, Reading, trace, watch, requested: id => pressed === id, again,
    enter: steps.enter, leave: steps.leave, endTurn: steps.endTurn,
  });
  graph.live = new Simulation(new Map(), defaultHz);
  let learned = false;
  let published = new Map<string, Results>();

  const works = (step: Step | undefined, sample: Seen | undefined) => !!step && background.busy(step.id) || !!sample?.late || !!sample?.passing?.busy;

  function seen(step: Step | undefined, sample: Seen | undefined): Seen | undefined {
    const job = step && background.job(step.id);
    if (!sample && step && job) sample = { inputs: job.inputs, value: emptyOutputs(step.outputs) };
    if (step && sample?.files) {
      const clock = addresses.clockFor(step.id);
      if (clock !== undefined) sample = { ...sample, report: { clock } };
    }
    if (!sample || !step) return sample;
    return { ...sample, busy: works(step, sample), value: values.fullOutputs.get(sample.value) ?? sample.value };
  }

  function* refresh(requested: readonly string[], time: number | null) {
    const visible = new Set(requested), needed = [...requested, ...pages.ids()];
    const { live } = graph;
    const showing = groups.enabled() && live.state.clock.tick >= 0 && !live.state.edited;
    const ready = waiting() || showing || presses.length && time !== null && live.target(time) === live.state.clock.tick ? undefined : yield* live.advance(time, { requested: needed });
    const { state, progress } = ready ?? { state: graph.live.state, progress: { next: null } };
    const steps = graph.live.visible(needed);
    const samples = state.observed ?? state.samples;
    const errors = Object.create(null), updates = Object.create(null), next = new Map();
    for (const { id } of steps) {
      const sample = samples.get(id);
      if (!sample && !waiting() && !state.retry?.has(id)) continue;
      const error = sample?.error ?? faultOf(id);
      if (error) errors[id] = error;
      const value = expose(id, sample?.value ?? emptyOutputs(stepOf(id).outputs));
      if (!visible.has(id)) continue;
      if (published.get(id) !== value) updates[id] = briefly(value);
      next.set(id, value);
    }
    const removed = Array.from(published.keys()).filter((id) => !next.has(id));
    const response = JSON.stringify({ updates, removed, errors, animate: progress.next != null });
    graph.live.state = state;
    published = next;
    doors.soon();
    return response;
  }

  function playPress(id: string, value: number) {
    const step = graph.live.plan.get(id);
    if (!step?.def.plays || groups.away(step.entry.owner) || !Number.isSafeInteger(value)) return;
    presses.push({ again: id, play: value, hand: true, changes: new Map() });
    groups.wake(id);
  }

  const makeInspector = () => given.inspector?.({ wall: clocks.wall, graph, lists, values, media, steps, radio, seen, faultOf });
  let inspect: ReturnType<typeof makeInspector>;
  const cards = make.cards({ ...shared, ...values, ...kinds, ...media, ...steps, background, seen, tidy, faultOf, readWarnings, works, Simulation, groups, radio });
  const { grabbedStarts, letGo, portCap, installUi, mediaError, nodeError, nodeWaits, previewSnapshot, landed, page, drew, forgetRows, uiAction, aim, describe } = cards;

  Object.defineProperty(globalThis, Symbol.for("gemma.media"), {
    value: Object.freeze({
      ...tools, reported: cards.reported, connection: addresses.connection, densityOfPage: addresses.density, frameRate: () => { clocks.note(); return graph.compiled ? filmRate[0] / filmRate[1] : pace.rate() ?? 60; }, monitor: () => schemes.entered("screen:", pages.monitor(watch.node?.id ?? "") ?? "") || undefined, delta: clocks.delta,
      take: (kind: Kind, value: unknown, path: string) => values.checkedValue(kind, values.readOnce(value), path), fromCard, lateTexture, lateMesh, fromRecord: (kind: Kind, value: unknown, path: string) => fromRecord(kind, value, path, false), pixelsAs, columnOf, glance: (value: Picture) => pictures.glance(forDisplay(value)), print: (bytes: Uint8Array) => new Print(pictures.swapped(bytes)), mediaError: (value: Picture, room?: Vector2) => mediaError(forDisplay(value), room), mediaIn, forDisplay, nodeError, nodeWaits, about: (value: unknown) => lists.isTable(value) ? lists.short(value) : values.about.get(value as object), isPicture, known: pictures.known, real: pictures.real,
      glanceAmong: (value: Picture, count: number) => pictures.glance(forDisplay(value), pictures.roomFor(count)),
      previewAmong(value: Picture, count: number) {
        const handle = forDisplay(value), copy = media.formed(values.about.get(handle));
        const view = (room = pictures.roomFor(count), stretch = false, pixels = false) => pictures.viewOf(handle, pixels, room, stretch);
        buffers.set(copy, new pictures.Seen(view, null, false, false));
        return copy;
      },
      model: (mesh: Mesh) => media.models.get(mesh), patiently,
      runOnPress() { runOnPress = true; },
      played: () => watch.node?.draft?.play,
      reconnected: (name: string) => watch.node?.draft?.reconnected?.includes(name) ?? false,
      request: addresses.request,
      view(handle: Picture, room: Vector2) {
        const view = pictures.viewOf(handle, false, room, true);
        if (view && !view.print) {
          view.print = new Print(pictures.print(view), view.number);
          pictures.printed.set(view.print, new WeakRef(view));
        }
        return view;
      },
      sketch(drawing: Drawing) {
        const { boxOf, lightness, markup } = graphics("drawing.ts"), [left, low, right, high] = boxOf(drawing);
        return { width: right - left, height: high - low, middle: [(left + right) / 2, (low + high) / 2], lightness: () => lightness(drawing), markup: (sheet: Parameters<typeof markup>[1]) => markup(drawing, sheet) };
      },
      networks: addresses.networks,
      midiClock: addresses.midiClock, sendClock: addresses.sendClock,
      exampleTime: () => mute && watch.moment?.rehearsal !== undefined ? Date.UTC(2026, 11, 24, 15, 32, 8) + performance.now() : undefined,
      get sendLights() { steps.hold(); return addresses.sendLights; },
      lightLevels(protocol: string, universe: number) {
        clocks.available();
        given.addressed?.(watch.node?.id ?? "", "lights:");
        return addresses.lightLevels(protocol, universe);
      },
      read: ((address: string) => {
        clocks.available();
        steps.hold();
        return outside.read(address);
      }) as Outside["read"],
      get write() { steps.hold(); return outside.write; },
      get keep() { steps.hold(); return outside.keep; },
      get download() { steps.hold(); return outside.download; },
      get speaker() { steps.hold(); return outside.speaker; },
      typeOf, plugged, kindOf, equalValues: sameValue, plural, fileFilters, light, picker: schemes.picker, entered: schemes.entered, printed: schemes.printed,
      lightLimit: Reflect.has(globalThis, Symbol.for("gemma.less")) ? undefined : lightLimit,
      get card() { return pictures.card; },
    }),
  });

  return (payload: Order, module?: Module) => {
    const [operation, arg, config, values, extra, more] = payload;
    switch (operation) {
      case "installUi": return installUi(arg, config);
      case "playPress": return playPress(arg, config);
      case "uiAction": {
        runOnPress = false;
        const step = stepOf(arg, "action"), updates = uiAction(step, config, values, extra);
        const play = Reflect.get(updates, Symbol.for("gemma.play"));
        if (Number.isSafeInteger(play)) {
          if (groups.away(step.entry.owner)) return JSON.stringify({ values: {}, play });
          playPress(arg, play);
        }
        if (values?.gesture === "press" && Object.keys(updates).length) action = arg;
        return JSON.stringify({ values: updates, free: Object.keys(updates).filter(key => updates[key] === undefined) });
      }
      case "aim": return JSON.stringify(aim(stepOf(arg, "action"), config, values, extra));
      case "letGo": return letGo();
      case "disable": {
        const step = graph.live.plan.get(arg);
        if (step) disable(step, { display: config }, values);
        return;
      }
      case "finish":
        return finishFilm(arg).finally(async () => {
          savers.play(false);
          await savers.drain(pictures.flush);
          savers.clear();
          sound.reset();
          exposed.clear();
          addresses.clear();
          graph.compiled = undefined;
          pictures.patient(usual);
          pictures.renew();
          film.patient(false);
        });
      case "buffer": {
        let buffer = undefined as ReturnType<typeof bufferFor> | undefined;
        inspected(arg, config, handle => {
          if ((values === "print" || values === "exr") && isPicture(handle)) {
            const pixels = pictures.read(handle, values === "exr" ? "rgba16f" : media.printFormat(handle));
            buffer = new Uint8Array(pixels.buffer, pixels.byteOffset, pixels.byteLength);
          } else buffer = bufferFor(handle as Picture | Mesh, values ?? undefined);
        });
        return buffer instanceof Float16Array ? Float32Array.from(buffer) : buffer;
      }
      case "filmed": {
        let view = null as ReturnType<typeof media.filmed> | null;
        inspected(arg, config, handle => {
          if (isPicture(handle)) view = media.filmed(handle);
        });
        return view && { json: JSON.stringify(view.size), blocks: [view.data] };
      }
      case "picture": return picture(arg, config);
      case "pose": return pose(arg, config);
      case "photo": return photo(arg);
      case "inspect":
        inspect ??= makeInspector();
        return inspect?.poll(arg, config);
      case "hang": return hang(arg, config, values, extra);
      case "rest": return graphics("pass.ts").rest();
      case "held": return graphics("pass.ts").budget.taken;
      case "draws": {
        const value = (graph.live.state.observed ?? graph.live.state.samples).get(arg)?.value?.[config];
        return value === undefined ? null : isPicture(value);
      }
      case "faults": return JSON.stringify(faults());
      case "sizes": return JSON.stringify(sizes());
      case "feeds": return feeds(arg, config);
      case "traceValues": return traceValues();
      case "register":
        return register(arg, module?.default as Module["default"], payload);
      case "compileWGSL": return JSON.stringify(known(arg).compileWGSL!(config));
      case "misfits":
        return JSON.stringify(misfits(arg, config));
      case "print": return JSON.stringify(print(arg));
      case "ports":
        if (cards.inEditor()) pictures.open();
        return JSON.stringify(kinds.resolveGraph(arg));
      case "execute":
        exposed.clear();
        return Promise.resolve(inMode("exact", () => patiently(() => standalone(arg, config, values)))).then(result => JSON.stringify(briefly(expose(arg, result))));
      case "previewPlan": {
        const plan = buildPlan(arg, config, graph.live.hz === values ? graph.live : undefined);
        forgetRows(plan);
        inspect?.clear();
        Object.assign(graph.live, { plan, hz: values });
        return;
      }
      case "forget":
        sound.reset();
        film.reset();
        eyes.reset();
        forgetRows(new Map());
        inspect?.clear();
        graph.live.plan = new Map();
        return;
      case "spare": return patiently(() => cards.spare(arg, config), "preview");
      case "snapshot": {
        pace.shown(graph.live.state.clock.tick);
        const playing = !arg.whole && !calm && (arg.view.rate || addresses.playing);
        return patiently(() => previewSnapshot(arg), playing ? "preview" : "calm");
      }
      case "landed": return patiently(() => landed(arg), "preview");
      case "page": return patiently(() => page(arg, config, values), config === null ? "calm" : "preview");
      case "live": {
        exposed.clear();
        const prior = graph.live.hz === values ? graph.live : undefined;
        const away = new Set(extra), entries = prior ? parted(prior, config, away) : config;
        const next = new Simulation(buildPlan(arg, entries, prior), values, prior);
        if (away.size || groups.parted()) next.state.changed = undefined;
        if (!prior) {
          pending = undefined;
          background.sync();
          addresses.samples.reset();
          published.clear();
        }
        forgetRows(next.plan, away);
        for (const step of graph.live.plan.values()) {
          const { id, def, entry } = step, current = next.plan.get(id);
          steps.detach(step, current);
          if (current?.def.request !== def.request || current.def.local !== def.local || current.entry.owner !== entry.owner) addresses.leave(id);
        }
        changedByHand(prior?.plan, next.plan, config, away);
        inspect?.clear();
        graph.live = next;
        groups.install(!prior, away);
        background.sync(graph.live.plan);
        return;
      }
      case "facePorts": {
        const step = graph.live.plan.get(arg), card = step && (step.layout?.card ?? describe(step).card);
        return JSON.stringify(card?.ports ?? null);
      }
      case "preview": {
        const plan = buildPlan(arg.map(step => step.id), arg);
        const displays = Object.fromEntries(Array.from(plan, ([id, step]) => [id, describe(step, undefined, clocks.fixed(0, graph.live.hz), undefined, undefined, false, null, config ?? undefined)]));
        return JSON.stringify(displays, function (key, value) {
          return key === "pixels" && this.pixels instanceof Print ? Bun.zstdCompressSync(this.pixels.bytes).toBase64() : value;
        });
      }
      case "portCap":
        return JSON.stringify(portCap());
      case "reload": {
        addresses.refresh();
        const stale = graph.live.plan.keys().filter(id => addresses.stampsOf(id).some(([, stamp]) => stamp === null));
        revive(stale);
        return;
      }
      case "refresh":
        return withFreshBuffers(() => finish(refresh(arg, config), "live"));
      case "shutdown": return shutdown();
      case "settle":
        return background.settle(arg).then(String);
      case "reset": {
        pending = undefined;
        presses.length = 0;
        pressed = action = undefined;
        const { plan, hz } = graph.live;
        inspect?.clear();
        graph.live = new Simulation(buildPlan([...plan.keys()], [...plan.values()].map(({ entry }) => entry)), hz);
        groups.install(true);
        background.sync();
        sound.reset();
        film.reset();
        eyes.reset();
        savers.reset();
        addresses.reset();
        pace.rest();
        devices.listens = false;
        published.clear();
        exposed.clear();
        return;
      }
      case "touch": return addresses.came(arg);
      case "retry": return ferry.retry(arg);
      case "thin": return ferry.thin(arg);
      case "passNotes":
        for (const id of arg) addresses.passNotes(id);
        return;
      case "borders": return JSON.stringify(groups.borders());
      case "withdraw": return groups.withdraw(arg);
      case "arrive": return groups.arrive(arg, config);
      case "renew": return groups.renew();
      case "join": return groups.join(arg);
      case "memories": return memories(arg);
      case "recall": {
        for (const [id, memory] of Object.entries(arg)) {
          const step = graph.live.plan.get(id);
          if (step?.entry.kind === memory.kind && !groups.away(step.entry.owner)) addresses.takeNotes(id, memory.notes);
        }
        return;
      }
      case "windows": return JSON.stringify(pages.arrange(arg));
      case "webcams": return JSON.stringify(cameras.lines());
      case "listens": return String(devices.listens);
      case "perform": {
        cameras.play(arg);
        if (!arg) pace.rest();
        const changed = String([addresses.perform(arg), eyes.play(arg), savers.play(arg)].some(Boolean));
        return arg ? changed : savers.drain(pictures.flush).then(() => changed);
      }
      case "move":
        pending = undefined;
        savers.move(arg, config, values, extra);
        return background.complete().then(() => {
          for (const { request } of definitions.values()) if (request[3]) request[3] = arg(request[3]);
          film.reset();
          keep();
          addresses.move(arg);
          sound.reset();
        });
      case "end": return savers.frame(arg * 1000, mute, filmRate);
      case "advance": return turn(arg, config);
      case "play": {
        const [slice, exact, busy, seek] = config;
        if (extra) addresses.samples.receive(extra, more ?? []);
        Object.assign(graph.live, { portrait: exact, busy });
        return turn(arg, { limit: 1, awake: values, seek, mode: exact ? "rehearsal" : "live" }, slice);
      }
      case "export": return exportOnly(arg, config);
      case "shutter": {
        const sim = exported();
        sim.lastTick = values === null ? undefined : Math.ceil((values - 5e-10) * sim.hz) - 1;
        sim.shutter = arg > 0 && config > 1 ? clocks.shutter(sim.rate!, arg, config, values) : undefined;
        return;
      }
      case "save":

        exported().selected = arg;
        savers.select(arg);
        return exportOnly({ node: arg, port: "savedFile" }, config);
      case "loudness":
        if (saved?.id !== arg || !saved.file) return "null";
        return sound.loudness(saved.file).then(report => JSON.stringify(report));
      case "saved": return JSON.stringify(saved?.id === arg ? saved.file : null);
      case "recordings": return JSON.stringify(recordings());
      case "recording": return exported().state.samples.get(arg)?.recorded?.();
      case "allow": return addresses.allow(arg, config);
      case "taken": return addresses.settled().then(() => JSON.stringify({ ...addresses.taken((graph.compiled ?? graph.live).plan, arg && new Set(arg)), film: film.used() }));
      case "compile":
        addresses.clear();
        exposed.clear();
        return compile(arg, config, values);
      default:
        fail(operation, "unknown operation");
    }
  };
};
