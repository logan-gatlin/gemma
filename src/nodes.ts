import { fileFilters, light, plural } from "../libraries/core/internal.ts";
import type { Kind, Mesh, Picture, Sound, Table } from "../libraries/core/index.ts";
import type { Drawing } from "../libraries/graphics/drawing.ts";
import type { Options } from "./simulation.ts";
import type { Canvas, Config, Doer, Draft, Entry, Fail, Given, Kinds, Mode, Order, Outside, Pixels, Plan, RanAt, Results, Sample, Samples, Seen, Shared, Shown, Sight, Simulation, Source, State, Step, Wants } from "./types.ts";

interface Module { readonly default: Parameters<Kinds["register"]>[1] }
type Compiled = NonNullable<Shared["graph"]["compiled"]>;

export default (given: Given) => {
  "use strict";
  const { lists, watch, core: { literal }, defaultHz, probe, clocks, sharing, graphics, Retold, troubleOf, spawn, make, mute, calm } = given;
  const { freezeTree } = lists;
  const graph = {} as Shared["graph"];
  const shared: Shared = {
    ...given, graph,
    isSound: (value): value is Sound => sound.isSound(value),
    fromRecord: (...given) => media.fromRecord(...given),
    enter: (...frame) => steps.enter(...frame),
    leave: outer => steps.leave(outer),
    locate: stack => cards.locate(stack),
    outside: () => outside,
    wait: (...job) => background.wait(...job),
  };
  const values = make.values(shared);
  const kinds = make.kinds({ ...shared, ...values });
  const media = make.media({ ...shared, ...values, ...kinds });
  const steps = make.steps({ ...shared, ...values, ...kinds, ...media });
  const { buffers, mediaIn, trace, strictly, emptyOutputs, portioned, Print, valueShape, checkedOutputs, limited, kept, sameValue, whole, bundler, Reading, Handed } = values, fail: Fail = values.fail;
  const { definitions, clearDefinition, register, recoverPorts, declared, print, resolveInputs, misfits, resolveOutputs, typeOf, kindOf, doubtful, judged } = kinds;
  const { forDisplay, fromCard, lateTexture, lateMesh, fromRecord, columnOf, bufferFor, pixelsAs, pack, opening, unpack, sizeOf, briefly, pictures } = media, { isPicture } = pictures;
  const {
    each, disable, LIVE, warned, devices, sound, reels, viewer, film, eyes, savers, handing, tools, runNode, resolveValues, buildPlan,
    carry, note, stuckAt, evaluate, items,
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

  const first = (value: unknown): unknown => Array.isArray(value) ? first(value.find(item => item !== null)) : value;
  const exposed = new Map<string, Map<string, Picture | Mesh>>();
  function withFreshBuffers<T>(evaluate: () => T) {
    exposed.clear();
    try {
      return evaluate();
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
    const handles = ids.flatMap(id => Object.values(observed.get(id)?.value ?? {}).map(first))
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
    const late = feeders(graph.live, id, false).values().some(id => observed.get(id)?.late || background.isLate(observed.get(id)?.job));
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
    const { samples, observed = samples } = graph.live.state, handle = first(observed.get(id)?.value?.[port]) ?? null;
    if (!isPicture(handle)) return { handle: null };
    pace.shown(graph.live.state.tick);
    if (handle === old) return { handle: null };
    const { hang, pictureOf } = graphics("pass.ts");
    pictures.enlist(pictureOf(handle).desk);
    return { handle, ticket: hang(handle, onto) };
  }

  function faults() {
    const { samples, observed = samples } = graph.live.state;
    return Object.fromEntries([...graph.live.plan.keys()].map(id => [id, observed.get(id)?.error ?? faultOf(id)]).filter(([, fault]) => fault));
  }

  const stepOf = (id: string, asked = id) => graph.live.plan.get(id) ?? fail(asked, "unknown node " + id);

  function upstream(plan: Plan, roots: readonly string[]) {
    const needed = new Set(roots);
    for (const id of needed) for (const [, from] of plan.get(id)?.wires ?? []) needed.add(from.node);
    return needed;
  }

  const feeders = ({ plan, speakers }: Pick<Simulation, "plan" | "speakers">, id: string, sound: boolean) =>
    upstream(plan, [id, ...sound ? speakers.map(step => step.id) : []]);

  const inFilm = ({ def, values: config }: Pick<Step, "def" | "values">) => typeof def.inFilm === "function" ? def.inFilm({ config }) : def.inFilm;

  function feeds(id: string, port: string) {
    const { samples, observed = samples } = graph.live.state;
    stepOf(id, "feeds");
    const needed = feeders(graph.live, id, true);
    let seconds: number | null = null;
    for (const id of needed) {
      const { outputs, shapes } = stepOf(id), { value, inputs } = observed.get(id) ?? {};
      const span = outputs.duration ? value?.duration : shapes.duration && inputs?.duration;
      if (typeof span === "number" && span > 0 && span < Infinity) seconds = Math.max(seconds ?? 0, span);
    }
    const resting = [...needed].filter(id => samples.get(id)?.came && inFilm(stepOf(id)));
    const shown = first(observed.get(id)?.value?.[port]), { width, height } = isPicture(shown) ? pictures.shapeOf(shown) : { width: 0, height: 0 };
    return JSON.stringify({ seconds, side: Math.max(width, height), sound: graph.live.speakers.length > 0, nodes: [...needed], shown: Object.fromEntries(resting.map(id => [id, samples.get(id)?.came])) });
  }

  const crowded = (count: number, bytes: number) => count >= 65536 || bytes >= 128 * 1024 * 1024;
  const Simulation = make.simulation({
    failedIn: pictures.failedIn, evaluate, carry, stuckAt, resolveValues, sameValue, emptyOutputs, portioned, items, each, holds: step => io.holds(step), awake: id => io.awake(id), repeats: () => !!graph.compiled && sound.asks(), settled: sound.taking, outdated: id => addresses.outdated(id), tidy, troubleOf, Retold, watch,
    begin(clock, ...seen) {
      watch.moment = clock;
      if (mode !== "live") addresses.refresh();
      else if (seen.length) wake(addresses.turn(clock.tick), ...seen);
    },
  });
  function tidy(sim: Pick<Simulation, "plan">, state: State, waits = false) {
    const sims = [{ plan: sim.plan, state }, ...[graph.live, graph.compiled].filter(sim => !!sim)];
    pictures.tidy(sims, [...grabbedStarts(), ...exposed.values().flatMap(ports => ports.values()), ...savers.holds(), ...addresses.holds(), ...poses.values().map(({ handle }) => handle)], waits);
    pictures.share(() => sims.flatMap(({ plan, state: { samples } }) => plan.values().filter(({ media }) => media.stores)
      .map(({ id, spread }) => [id, items.memoryOf(samples.get(id)?.previous?.state ?? null, spread.length)] as const).toArray()));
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

  function blame() {
    const { id, fault } = addresses.close() ?? {};
    if (id !== undefined && fault) throw strictly({ id }, fault);
  }

  function compile(order: readonly string[], entries: readonly Entry[], hz: number) {
    graph.compiled = Object.assign(new Simulation(buildPlan(order, entries), hz, undefined, true), { began: clocks.date() });
    const beats: unknown[] = [];
    warned.length = 0;
    pictures.patient("export");
    film.patient(true);
    savers.still();
    sound.reset();
    const attempt = (time: number | null): Partial<ReturnType<Simulation["advance"]>> & { readonly error?: unknown } => {
      const sim = exported();
      try {
        return inMode("exact", () => {
          const batch = sim.advance(time, { strict: true, limit: 1, mode: "exact" });
          blame();
          return batch;
        });
      } catch (error) {
        return { error };
      }
    };
    return (time: number | null) => orLate(() => withFreshBuffers(() => {
      const sim = exported(), { speakers, wanted } = sim;
      for (;;) {
        const { state, progress, error } = attempt(time), wants = sound.wants();
        film.flush(ranAt(sim));
        if (troubleOf(error).passing === "late") throw error;
        if (wants.length) return JSON.stringify({ wants, beats: beats.splice(0), warned: warned.splice(0) });
        if (!state || !progress) throw error;
        if (progress.steps) beats.push(...sounds({ state, speakers }));
        if (progress.reached) {
          const values: Record<string, unknown> = Object.create(null);
          for (const [id, { value }] of state.observed ?? state.samples)
            if (!wanted) values[id] = briefly(expose(id, value));
            else if (wanted.node === id) values[id] = briefly(expose(id, { [wanted.port]: value[wanted.port] ?? null }));
          const response = JSON.stringify({ values, wants, beats, warned });
          sim.state = state;
          beats.length = warned.length = 0;
          return response;
        }
        sim.state = state;
        if (sound.listens()) return JSON.stringify({ wants, beats: beats.splice(0), warned: warned.splice(0) });
      }
    }));
  }

  function recordings() {
    const { plan, state: { samples, observed = samples } } = exported(), seenOf = (id: string): Partial<Sample> => observed.get(id) ?? {};
    return plan.values().filter(({ def, wired }) => !!def.ahead && wired.has(def.ahead)).map(({ id, def, wires }) => {
      const behind = upstream(plan, wires.filter(([port]) => port !== def.ahead).map(([, from]) => from.node));
      const moves = [...behind].find(id => {
        const step = plan.get(id);
        return step && (step.held.length || step.def.connect || step.media.remembers || step.media.stores || seenOf(id).timed);
      });
      return [id, seenOf(id).recorded ? moves ?? null : id];
    }).toArray();
  }

  function exportOnly(wanted: Source, sound: boolean, shown: Table<Results>, fps: number) {
    const sim = exported(), needed = feeders(sim, wanted.node, sound), plan = new Map([...sim.plan].filter(([id]) => needed.has(id)));
    for (const step of plan.values()) if (step.def.connect && Object.keys(step.outputs).length && !inFilm(step)) throw strictly(step, LIVE + "fixed value instead");
    devices.exporting = true;
    const next = graph.compiled = Object.assign(new Simulation(plan, sim.hz, undefined, true), { began: sim.began, wanted });
    for (const step of plan.values()) {
      const came = step.kind === "@gemma/motion#frame-rate" ? { rate: fps } : shown[step.id];
      if (came) next.state.samples.set(step.id, { value: emptyOutputs(step.outputs), came: freezeTree(came) });
    }
  }

  const received = (step: Pick<Doer, "def" | "outputs"> & { readonly spread?: Step["spread"] }, value: unknown) => step.spread?.length && !step.def.connect ? items.receive(step as Step, value as Results) : Object.freeze(checkedOutputs(step.outputs, value));
  const io = make.io({ lists, sameValue, sizeOf, emptyOutputs, trace, whole, crowded, bundler, Reading, Handed, outside: clocks.outside, wall: clocks.wall, outputs: received });

  const known = (kind: string) => definitions.get(kind) ?? fail(kind, "unknown node kind");

  function standalone(kind: string, config: Config, given: Results, draft?: Draft) {
    const def = known(kind), cables = Object.keys(given);
    const typesOf = (wants: Table<Kind>) => freezeTree(Object.fromEntries(cables.filter(name => Object.hasOwn(wants, name)).map(name => [name, arrived(wants[name], given[name])])));
    let now = declared(def, config, cables);
    for (let turn = 0; turn < 2; turn++) now = declared(def, config, cables, typesOf(now.wants));
    const { values: settings, slots, order, unused, locals, wants, facts: { types, def: { names } } } = now, connected = Object.freeze(cables.filter(name => Object.hasOwn(types, name)));
    const inputs = Object.fromEntries(order.filter(name => !unused.includes(name)).map(name => [name, connected.includes(name) ? limited(slots[name].kind, given[name]) : locals[name] ?? (slots[name].free ? undefined : null)]));
    const instance = { ...def, names, connected }, facts = { types, def: instance }, { outputs } = resolveOutputs(def, settings, types, names);
    const clock = { tick: 0, hz: defaultHz }, media: Step["media"] = { reads: new Reading([...order, ...Object.keys(settings)]), remembers: true, last: null }, own = Object.freeze(Object.fromEntries(Object.entries(settings).filter(([name]) => !Object.hasOwn(wants, name))));
    if (def.background && spawn)
      return background.wait({ id: kind, def: instance, outputs, call: [kind, config, given] }, null, clock, {});
    const runner = { id: kind, def: instance, slots, wants, outputs, media, hands: handing({ def: instance, wants, outputs, media }) };
    steps.enter({ id: kind, ...facts, media } as Step, undefined, { clock });
    clocks.enter(clock);
    return runNode(runner, { ...own, ...inputs }, null, draft);
  }

  function arrived(kind: Kind, value: unknown): Kind {
    const fits = kind.union?.find(({ items, length }) => items && length !== undefined && length === (value as readonly unknown[] | null)?.length);
    return value === null ? literal(null) : fits ?? (["any", "one"].includes(kind.type) ? valueShape(value) : kind);
  }

  function sounds({ state: { tick, samples }, speakers }: Pick<Simulation, "state" | "speakers">) {
    const beat = sound.collect(tick, speakers.flatMap(({ id }) => samples.get(id)?.played ?? []));
    return beat ? [beat] : [];
  }

  function driven({ state: { samples }, drivers }: Pick<Simulation, "state" | "drivers">) {
    const now: Record<string, unknown> = {};
    for (const { id } of drivers)
      for (const [control, value] of samples.get(id)?.driven ?? []) {
        const others = now[control];
        now[control] = Array.isArray(others) && Array.isArray(value) ? [...others, ...value] : value;
      }
    for (const control of refused.keys())
      if (!Object.hasOwn(now, control)) refused.delete(control);
    if (said && sameValue(said, now)) return [];
    said = now;
    return [now];
  }

  function faultOf(id: string) {
    return io.error(id) ?? pages.fault(id) ?? cameras.fault(id) ?? savers.fault(id) ?? addresses.fault(id) ?? graph.live.state.samples.get(id)?.driven?.map(([control]) => refused.get(control)).find(Boolean);
  }

  function touch(news: Parameters<typeof addresses.came>[0]) {
    addresses.came(news);
    for (const [control, , trouble] of news) {
      if (!said || !Object.hasOwn(said, control)) continue;
      if (trouble) refused.set(control, trouble);
      else refused.delete(control);
      learned = true;
    }
    io.touch(news, id => (graph.live.state.observed?.get(id) ?? graph.live.glance(id))?.value ?? null);
  }

  const ranAt = ({ plan }: Pick<Simulation, "plan">): RanAt => id => {
    const step = plan.get(id);
    return step && (step.media.last?.start ?? 0);
  };

  const keep = () => {
    if (savers.flush(ranAt(graph.live))) pictures.flush();
  };

  let owed = 0;
  function advance(time: number | null, options: Options = {}) {
    const news = film.news().union(eyes.news()).union(savers.news()).union(addresses.news());
    if (news.size) revive(news);
    touch(pace.told());
    const { mode = "live" } = options, work = () => inMode(mode, () => background.advance(graph.live, time, options));
    const batch = patiently(work, mode === "live" ? options.hold ? "calm" : "tick" : options.hold ? "held" : "still"), { state, progress } = batch;
    if (mode === "exact") addresses.drain();
    for (const reels of [film, eyes, sound]) reels.flush(ranAt(graph.live));
    addresses.flush(ranAt(graph.live));
    const look = addresses.poll(), opening = sound.opening() + film.waiting() + addresses.busy() + (graph.live.began === undefined ? savers.busy() : 0);
    graph.live.state = state;
    keep();
    if (learned && !progress.steps) progress.io_changed = true;
    learned = false;
    if (opening || eyes.runs()) {
      progress.running = (progress.running ?? 0) + opening;
      progress.next ??= (state.tick + 1) / graph.live.hz;
    }
    if (look !== undefined) progress.look = Math.max(0, Math.min(progress.look ?? Infinity, look / 1000));
    if (addresses.stirs()) progress.next ??= (state.tick + 1) / graph.live.hz;
    const before = owed;
    owed = graph.live.owes(batch.steps);
    if (owed) progress.look = 0.016;
    if (owed < before) progress.io_changed = true;
    if (sound.follows()) progress.look = Math.min(progress.look ?? 1, 1);
    if (progress.reached && progress.next == null) pace.rest();
    doors.soon();
    return progress;
  }

  let glanced: { readonly state?: State; readonly seen: Record<string, Samples> } = { seen: {} };
  function inWindow(id: string): Shown | undefined {
    const { state } = graph.live, step = graph.live.plan.get(id);
    if (!step) return;
    if (glanced.state !== state) glanced = { state, seen: {} };
    let samples = state.observed ?? state.samples;
    if (!samples.has(id)) samples = glanced.seen[id] ??= graph.live.watch([id]);
    const { image } = seen(step, samples.get(id))?.inputs ?? {};
    return certain([image], step, samples) ? { image: image as Shown["image"], fit: step.def.window?.fit } : undefined;
  }

  function lacks(step: Step | undefined, samples: Samples, met = new Set<string>()): boolean {
    return !!step?.wires.some(([, { node, port }]) => {
      const sample = samples.get(node);
      if (met.has(node) || sample?.value?.[port] != null) return false;
      met.add(node);
      return graph.live.state.tick < 0 || !!(sample?.late || (sample?.error ?? sample?.passing ?? faultOf(node))) || lacks(graph.live.plan.get(node), samples, met);
    });
  }

  const certain = (values: readonly unknown[], step: Step, samples: Samples) => !values.includes(undefined) && !(values.includes(null) && lacks(step, samples));

  function inCamera(id: string) {
    const shown = addresses.shown(id);
    if (shown) return { ...shown, on: true, name: id.slice("camera:".length) };
    const { state: { observed, samples }, plan } = graph.live, step = plan.get(id), { inputs } = seen(step, (observed ?? samples).get(id)) ?? {};
    if (!inputs || !step?.def.camera) return;
    const { image } = inputs, { fit, ...ports } = step.def.camera, name = inputs[ports.name] as string | null, on = inputs[ports.on];
    return certain([image, name, on], step, observed ?? samples) ? { image: image as Shown["image"], on, name: name?.trim() || step.def.title || "", fit } : undefined;
  }

  let casting: { readonly plan?: Plan; readonly ids: readonly string[] } = { ids: [] };
  function castingIds() {
    const { plan } = graph.live;
    if (casting.plan !== plan) casting = { plan, ids: [...plan.values()].filter(({ def }) => def.camera).map(({ id }) => id) };
    return casting.ids;
  }

  function workedOut() {
    const { tick, edited, observed } = graph.live.state;
    return tick < 0 || !edited || !!observed;
  }

  const noticed = () => { learned = true; };
  const pace = make.pace(clocks.wall);
  const doors = make.doors({ clocks, trace, troubleOf, ready: workedOut, shown() { pace.shown(graph.live.state.tick); }, news: noticed, fitted(image, size, fit = graphics("resize.ts").whole) {
    const picture = fit(image, size);
    if (!isPicture(picture)) fail("fit", "expected a picture");
    const remote = graphics("pass.ts").pictureOf(picture);
    pictures.enlist(remote.desk);
    return remote;
  }, flush() {
    pictures.flush();
    tidy(graph.live, graph.live.state);
  } });
  const pages = make.pages({ sharing, seen: id => addresses.shown(id) ?? inWindow(id), doors });
  const cameras = make.cameras({ ...reels, viewer, sameValue, seen: inCamera, ids: () => [...castingIds(), ...addresses.cameras()], news: noticed, doors });

  const learn = (news: Parameters<typeof sound.learn>[0]) => revive(sound.learn(news));

  function sentBy() {
    const ids = [...io.sent() ?? [], ...cameras.sent()];
    return ids.length ? ids : undefined;
  }

  let listed: readonly NonNullable<ReturnType<typeof io.watched>>[] = [];
  function watched() {
    const now = [io.watched(), addresses.lines()];
    if (!now.some(Boolean)) return undefined;
    listed = now.map((news, i) => news ?? { controls: listed[i]?.controls ?? [], fresh: [] });
    return { controls: listed.flatMap(({ controls }) => controls), fresh: listed.flatMap(({ fresh }) => fresh) };
  }

  const about = () => ({ wants: sound.wants(), watched: watched(), sent: sentBy(), taken: savers.taken(ranAt(graph.live)), asked: addresses.asked(), said: addresses.said() });

  function wake(ids: Iterable<string>, ...seen: readonly (Samples | undefined)[]) {
    for (const id of ids) for (const samples of seen) {
      const sample = samples?.get(id);
      if (sample) samples?.set(id, { ...sample, raw: undefined, timed: 1 });
    }
  }

  function revive(ids: Iterable<string>) {
    const { state } = graph.live, samples = new Map(state.samples);
    wake(ids, samples);
    graph.live.state = { ...state, samples, observed: undefined, previews: undefined, edited: true };
    learned = true;
  }

  const schemes = make.schemes({ ...given, fail, picture: value => values.checkedValue(given.core.texture(), value, "write") as Picture });
  const addresses = make.addresses({ ...given, fail, schemes, mode: () => mute ? "rehearsal" : mode, news: noticed, note, place: sound.place, see: eyes.read, useDevice: reels.useDevice, trouble: name => cameras.fault(name) ?? pages.fault(name), again: id => background.again(id) });
  let { outside }: { readonly outside: Outside } = addresses, envoy: ReturnType<typeof make.envoy> | undefined;
  const background = make.background({
    addresses, io, clocks, probe, sameValue, emptyOutputs, portioned, Reading, freezeTree, trace, troubleOf, Retold, pack, unpack, opening, spawn, each, pictures, items, kept, watch, warned, stuckAt, stopped: steps.stopped,
    outputs: received,
    draw(step, show, [inputs, memory, whole], clock, heard) {
      const outer = watch.node, { both, make } = steps.lookWith(step.runner, show, inputs, memory);
      steps.enter(step, undefined, { clock, all: () => whole ?? [both[0], Object.freeze({ ...both[1], item: 0 })] });
      try {
        return clocks.within(clock, make, heard);
      } finally {
        steps.leave(outer);
      }
    },
    async perform(task, inputs, previous, draft) {
      const { id, entry, call } = task;
      const work = async () => {
        if (call) return await standalone(...call, draft);
        const step = buildPlan([id], entry ? [entry] : [], undefined, draft.heard).get(id) ?? fail(id, "unknown node");
        steps.enter(step, Object.values(inputs), { draft, clock: task });
        draft.step = step;
        step.media.reads.take(draft.read ?? []);
        step.media.reads.begin();
        return await step.run(inputs, previous, draft);
      };
      try {
        return await (envoy?.during(task, draft, work) ?? work());
      } finally {
        steps.leave(null);
      }
    },
  });
  graph.live = new Simulation(new Map(), defaultHz);
  let learned = false, said: Results | undefined;
  const refused = new Map<string, string>();
  let published = new Map<string, Results>();

  const works = (step: Step | undefined, sample: Seen | undefined) => background.busy(step, sample) || !!sample?.late || !!sample?.passing?.busy;

  function seen(step: Step | undefined, sample: Seen | undefined, wants?: Wants): Seen | undefined {
    if (!sample || !step?.spread.length) return sample;
    return { ...sample, busy: works(step, sample),
      ...items.shown(step, sample.inputs ?? {}, sample.value, sample.previous, wants) } as Seen;
  }

  function refresh(requested: readonly string[], time: number | null) {
    const visible = new Set(requested), needed = [...requested, ...pages.ids()];
    const { state, progress } = graph.live.advance(time, { requested: needed });
    const steps = graph.live.demand(needed);
    const samples = state.observed ?? state.samples;
    const errors = Object.create(null), updates = Object.create(null), next = new Map();
    for (const { id } of steps) {
      const sample = samples.get(id);
      if (!sample) continue;
      const error = sample.error ?? faultOf(id);
      if (error) errors[id] = error;
      const value = expose(id, sample.value);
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

  const cards = make.cards({ ...shared, ...values, ...kinds, ...media, ...steps, background, seen, tidy, faultOf, works, Simulation });
  const { grabbedStarts, letGo, portCap, installUi, mediaError, nodeError, nodeWaits, checked, drawPictures, previewSnapshot, forgetRows, uiAction, paintSnapshot, describe } = cards;

  Object.defineProperty(globalThis, Symbol.for("gemma.media"), {
    value: Object.freeze({
      ...tools, delta: clocks.delta,
      take: (kind: Kind, value: unknown, path: string) => values.checkedValue(kind, values.readOnce(value), path), fromCard, lateTexture, lateMesh, fromRecord: (kind: Kind, value: unknown, path: string) => fromRecord(kind, value, path, false), pixelsAs, columnOf, glance: (value: Picture) => pictures.glance(forDisplay(value)), shrink: (...given: Parameters<typeof pictures.shrink>) => pictures.shrink(...given), print: (bytes: Uint8Array) => new Print(pictures.swapped(bytes)), mediaError: (value: Picture) => mediaError(forDisplay(value)), mediaIn, forDisplay, nodeError, nodeWaits, about: (value: unknown) => lists.isTable(value) ? lists.short(value) : values.about.get(value as object), isPicture, known: pictures.known, real: pictures.real,
      view(handle: Picture) {
        const view = pictures.viewOf(forDisplay(handle));
        if (view) view.print ??= new Print(view.data as Uint8Array, view.number);
        return view;
      },
      sketch(drawing: Drawing) {
        const { boxOf, markup } = graphics("drawing.ts"), [left, low, right, high] = boxOf(drawing);
        return { width: right - left, height: high - low, middle: [(left + right) / 2, (low + high) / 2], markup: (sheet: Parameters<typeof markup>[1]) => markup(drawing, sheet) };
      },
      read: ((address: string) => {
        clocks.available();
        return outside.read(address);
      }) as Outside["read"], get write() { return outside.write; }, get keep() { return outside.keep; }, get download() { return outside.download; },
      typeOf, kindOf, equalValues: sameValue, createSound: sound.create, describeSound: sound.describe, plural, fileFilters, light,
      get card() { return pictures.card; },
    }),
  });

  return (payload: Order, module?: Module) => {
    const [operation, arg, config, values, extra, more] = payload;
    switch (operation) {
      case "installUi": return installUi(arg, config);
      case "uiAction": {
        const updates = uiAction(stepOf(arg, "action"), config, values, extra);
        return JSON.stringify({ values: updates, free: Object.keys(updates).filter(key => updates[key] === undefined) });
      }
      case "letGo": return letGo();
      case "disable": {
        const step = graph.live.plan.get(arg);
        if (step) disable(step, { display: config }, true);
        return;
      }
      case "clearBuffers":
        exposed.clear();
        addresses.clear();
        graph.compiled = undefined;
        pictures.patient(usual);
        pictures.renew();
        film.patient(false);
        devices.exporting = false;
        return;
      case "buffer": {
        let buffer = undefined as ReturnType<typeof bufferFor> | undefined;
        inspected(arg, config, handle => { buffer = bufferFor(handle as Picture | Mesh, values ?? undefined); });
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
      case "hang": return hang(arg, config, values, extra);
      case "rest": return graphics("pass.ts").rest();
      case "held": return graphics("pass.ts").budget.taken;
      case "gave": return (graph.live.state.observed ?? graph.live.state.samples).get(arg)?.value?.[config] ?? null;
      case "faults": return JSON.stringify(faults());
      case "feeds": return feeds(arg, config);
      case "check": return JSON.stringify(checked(arg, config, values));
      case "clearDefinition":
        return clearDefinition();
      case "register":
        return register(arg, module?.default as Module["default"], payload);
      case "recoverPorts":
        return recoverPorts();
      case "judged": return background.settle(arg, () => !doubtful()).then(() => JSON.stringify(judged()));
      case "misfits":
        return JSON.stringify(misfits(arg, config));
      case "print": return JSON.stringify(print(arg));
      case "inputs":
        return JSON.stringify(resolveInputs(arg, config, values, extra, more));
      case "outputs": return JSON.stringify(resolveOutputs(known(arg), config, values, more as Table<readonly string[]>, extra));
      case "execute":
        return inMode("exact", () => patiently(() => withFreshBuffers(() => JSON.stringify(briefly(expose(arg, standalone(arg, config, values) as Results))))));
      case "previewPlan": {
        const plan = buildPlan(arg, config, graph.live.hz === values ? graph.live : undefined);
        forgetRows(plan);
        Object.assign(graph.live, { plan, hz: values });
        return;
      }
      case "forget":
        film.reset();
        eyes.reset();
        forgetRows(new Map());
        graph.live.plan = new Map();
        return;
      case "draw": return drawPictures(arg, config, values, extra, more);
      case "snapshot":
        pace.shown(graph.live.state.tick);
        return previewSnapshot(arg);
      case "paintSnapshot": case "paintAhead": return paintSnapshot(arg, config);
      case "live": {
        exposed.clear();
        const prior = graph.live.hz === values ? graph.live : undefined;
        const next = new Simulation(buildPlan(arg, config, prior), values, prior);
        if (!prior) {
          io.sync();
          published.clear();
        }
        forgetRows(next.plan);
        for (const { id, def } of graph.live.plan.values()) if (next.plan.get(id)?.def.request !== def.request) addresses.leave(id);
        graph.live = next;
        io.sync(graph.live.plan);
        background.sync(graph.live.plan, graph.live.state);
        return;
      }
      case "preview": {
        const plan = buildPlan(arg.map(step => step.id), arg);
        return JSON.stringify(Object.fromEntries(Array.from(plan, ([id, step]) => [id, describe(step, undefined, 0, undefined, undefined, false, null, config ?? undefined)])));
      }
      case "portCap":
        return JSON.stringify(portCap());
      case "refresh":
        return withFreshBuffers(() => refresh(arg, config));
      case "shutdown":
        io.sync();
        savers.end();
        return background.shutdown().then(addresses.settled);
      case "settle":
        return background.settle(arg).then(String);
      case "serve":
        if (values) ({ outside } = envoy = make.envoy({ ...given, fail, schemes, port: arg, say: config, bell: values }));
        return background.serve(arg, config, envoy?.hears);
      case "reset":
        items.pick(arg);
        io.sync();
        io.sync(graph.live.plan);
        for (const step of graph.live.plan.values()) {
          step.timeout = step.displayTimeout = step.past = undefined;
        }
        graph.live = new Simulation(graph.live.plan, graph.live.hz);
        background.sync(graph.live.plan);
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
      case "touch": return touch(arg);
      case "listen": return io.listen().then(() => JSON.stringify(io.watched()?.controls ?? []));
      case "windows": return JSON.stringify(pages.arrange(arg));
      case "webcams": return JSON.stringify(cameras.lines());
      case "listens": return String(devices.listens);
      case "perform":
        cameras.play(arg);
        if (!arg) pace.rest();
        return String([addresses.perform(arg), ...[eyes, savers].map(devices => devices.play(arg))].some(Boolean));
      case "move":
        for (const { request } of definitions.values()) if (request[3]) request[3] = arg(request[3]);
        film.reset();
        keep();
        savers.move(arg, config, values);
        addresses.move(arg);
        return sound.move(arg);
      case "learn": return learn(arg);
      case "hear": return sound.receive(arg, config, values);
      case "advance": return orLate(() => {
        exposed.clear();
        const progress = advance(arg, config);
        return JSON.stringify({ ...progress, beats: progress.steps ? sounds(graph.live) : [], driven: progress.steps ? driven(graph.live) : [], ...about() });
      });
      case "stand": return orLate(() => {
        const { live } = graph, { tick } = live.state;
        if (config && tick >= 0 && background.owes()) advance(tick / live.hz, { limit: 1, mode: "exact" });
        return background.stand(arg).then(String);
      });
      case "play": return orLate(() => patiently(() => {
        exposed.clear();
        const [slice, exact, busy] = config, end = clocks.wall() + slice;
        Object.assign(graph.live, { began: exact ? Date.UTC(2026, 11, 24, 15, 32, 8) : undefined, busy });
        if (extra) sound.receive(...extra, more ?? []);
        let steps = 0, io_changed = false;
        const beats = [], drives = [];
        for (;;) {
          const progress = advance(arg, { limit: 1, awake: values, mode: exact ? "rehearsal" : "live" });
          steps += progress.steps;
          if (progress.steps) {
            beats.push(...sounds(graph.live));
            drives.push(...driven(graph.live));
          }
          io_changed ||= !!progress.io_changed;
          if (progress.reached || progress.listening || exact && (progress.running || sound.listens()) || clocks.wall() >= end)
            return JSON.stringify({ ...progress, steps, io_changed, beats, driven: drives, ...about() });
        }
      }, config[1] ? "still" : "tick"));
      case "export": return exportOnly(arg, config, values, extra);
      case "recordings": return JSON.stringify(recordings());
      case "recording": return exported().state.samples.get(arg)?.recorded?.();
      case "allow": return addresses.allow(arg, config);
      case "taken": return addresses.settled().then(() => JSON.stringify(addresses.taken(graph.live.plan)));
      case "compile":
        addresses.clear();
        exposed.clear();
        return compile(arg, config, values);
      default:
        fail(operation, "unknown operation");
    }
  };
};
