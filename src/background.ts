import type { Sent } from "./envoy.ts";
import type { Options, Progress } from "./simulation.ts";
import type { Addresses, Clock, Distant, Doer, Draft, Errand, Fault, Given, Items, Job, Media, Memory, Passes, Pictures, Plan, Reply, Results, Sample, Say, Show, Simulation, State, Step, Steps, Thread, Values, Wanted } from "./types.ts";

interface Task extends Sent, Pick<Doer, "id" | "entry" | "call">, Clock, Pick<Errand, "value" | "media" | "fresh" | "again"> { readonly read?: readonly string[]; readonly patience: Parameters<Pictures["patient"]>[0]; readonly heard: boolean }
interface Look extends Pick<Reply, "value" | "media">, Clock { readonly look: string; readonly turn?: number }
interface Surroundings extends Pick<Values, "sameValue" | "emptyOutputs" | "portioned" | "trace" | "kept" | "Reading">, Pick<Media, "pack" | "unpack" | "opening" | "pictures">, Pick<Given, "clocks" | "probe" | "Retold" | "troubleOf" | "spawn" | "watch"> {
  readonly addresses: Addresses; readonly items: Items; readonly each: Steps["each"]; readonly stuckAt: Steps["stuckAt"]; readonly freezeTree: Given["lists"]["freezeTree"]; readonly warned: Steps["warned"];
  outputs(step: Pick<Doer, "def" | "outputs"> & { readonly spread?: Step["spread"] }, value: unknown): Results; perform(task: Task, inputs: Results, previous: Memory | null, draft: Draft): Results | Promise<Results>;
  readonly stopped: Steps["stopped"]; draw(step: Step, show: Show, given: Looked, clock: Clock, heard: () => void): unknown;
}
type Looked = readonly [inputs: Results, memory: Memory, whole?: readonly [given: Results, held: Results]];
type Paired = Pick<Wanted, "step" | "inputs">;

export default (api: Surroundings) => {
  "use strict";
  const { addresses, clocks, probe, sameValue, emptyOutputs, portioned, Reading, outputs, freezeTree, trace, troubleOf, Retold,
    pack, unpack, opening, perform, draw, stopped, spawn, each, pictures, items, kept, watch, warned, stuckAt } = api;
  const THREADS = 8;
  const IDLE = 30_000;
  const GRACE = 100, TRIFLE = 10;
  const BUDGET = watch.budget || 2_000;
  const PATIENCE = BUDGET / 2;
  const HANGS = 2.5 * BUDGET;
  const LAST_GRACE = 10_000;
  const LINGER = 60_000, LONGEST = 90_000;
  const REPORTS = 16, GLANCE = 10;

  const threads = new Map<string, Thread>();
  const ending = new Set<Thread>();
  const waiting = new Set<Errand>();
  const jobs = new Map<string, Job>();
  let steps: readonly Step[] = [], serial = 0, reported = false, moment: number | null | undefined;

  function close(thread: Thread) {
    if (threads.get(thread.id) === thread) threads.delete(thread.id);
    clearTimeout(thread.timer);
    thread.run = undefined;
    if (thread.native()) ending.add(thread);
    thread.stop();
  }

  const distant = new WeakMap<object, Distant>(), numberOf = (show: Show) => distant.get(show)?.number ?? "";
  const holding = (handles: readonly unknown[]) => handles.some(handle => typeof handle === "function");
  function distantIn(thread: Thread) {
    return (number: string) => {
      const far: Distant = { number }, show = () => shown(thread, show, far);
      distant.set(show, far);
      return show;
    };
  }

  function shown(thread: Thread, show: Show, far: Distant) {
    const { look, step, all, draft } = watch.node ?? {}, { tick, hz, began } = watch.moment ?? { tick: 0, hz: 1 }, { answer, asking } = far, basis = look?.basis ?? [];
    const { known } = thread, open = threads.get(thread.id) === thread && known && step && draft;
    if (answer && (!open || answer.passing !== "late" && (!answer.timed || answer.tick === tick) && sameValue(answer.basis, basis))) {
      if (answer.error) throw new Retold(answer.error);
      if (answer.timed) clocks.note();
      return answer.value;
    }
    if (!open) return null;
    if (!asking) {
      const [, inputs, outputs, state] = basis;
      const { handles, ...packed } = pack([show, inputs, { inputs, outputs, state }, step.spread.length ? all?.() : undefined], { known: known.handles, sends: true, numberOf });
      pictures.flush();
      far.asking = { basis, tick, handles, since: clocks.wall(), starved: thread.starved() };
      thread.asked.set(far.number, far);
      thread.port.postMessage({ look: far.number, turn: known.turn, tick, hz, began, ...packed });
    } else if (watch.budget && !thread.run && clocks.wall() - asking.since >= BUDGET) {
      asking.since += asking.starved();
      if (clocks.wall() - asking.since >= BUDGET) {
        close(thread);
        far.answer = { basis, tick, error: stopped(step, `function ${look?.name}`) };
      }
    }
    if (!answer || answer.error) throw pictures.card.trouble("late");
    (draft.effects ??= {}).late = true;
    return answer.value;
  }

  function answered(thread: Thread, { look = "", error, passing, timed, ...parcel }: Reply) {
    const far = thread.asked.get(look), asking = far?.asking;
    thread.asked.delete(look);
    if (!far || !asking) return;
    const { basis, tick, handles } = asking;
    far.asking = undefined;
    far.answer = { basis, tick, error, passing, timed, value: error || passing ? far.answer?.value : unpack(parcel, handles).value };
    reported = true;
  }

  function open(run: Errand<Doer>, reply: Reply) {
    const work = reply.error || run.cancelled ? null : opening(reply, run.handles, run.job?.joined, distantIn(run.thread as Thread));
    pump();
    (function next() {
      try {
        const step = run.cancelled ? undefined : work?.next();
        if (step && !step.done) return setImmediate(next);
        reply.opened = step?.value;
        know(run.thread as Thread, reply);
      } catch (error) {
        reply.error = trace(error);
      }
      conclude(run, reply);
    })();
  }

  function know(thread: Thread, { turn, opened }: Reply) {
    if (opened) thread.known = holding(opened.handles) ? { turn, handles: opened.handles } : undefined;
  }

  function launch({ id, def }: Doer) {
    const thread: Thread = { id, asked: new Map(), request: def.request, ...(spawn as Exclude<typeof spawn, false | undefined>)([def.request], () => {
      ending.delete(thread);
      if (threads.get(id) !== thread) return;
      const { run } = thread;
      threads.delete(id);
      clearTimeout(thread.timer);
      hears(run, (run?.step as Step | undefined)?.media?.reads.names);
      conclude(run, { error: "The code ended its own thread" });
    }) };
    thread.port.onmessage = ({ data }: { readonly data: Reply }) => {
      if (data.connect) return thread.connect?.(data);
      if (data.asks) return addresses.hear(thread, thread.run, data);
      const { run } = thread;
      if (threads.get(id) === thread && data.look !== undefined) return answered(thread, data);
      if (threads.get(id) !== thread || !run) return;
      if (data.read !== undefined) return hears(run, [data.read]);
      if ("report" in data) {
        run.report = unpack(data, run.handles).value as Results;
        reported ||= !run.cancelled;
        return;
      }
      release(thread, data.fatal || !!run.cancelled && !thread.native());
      open(run, data);
    };
    threads.set(id, thread);
    return thread;
  }

  function hears(run: Errand<Doer> | undefined, names: Iterable<string> = []) {
    for (const name of names) if (name) run?.read?.note(name);
      else (run as Errand).step.media.remembers = true;
  }

  function release(thread: Thread, broken?: boolean) {
    const resident = thread.run?.step.def.background;
    thread.run = undefined;
    if (broken) return close(thread);
    for (const { asking } of thread.asked.values()) if (asking) asking.since = clocks.wall();
    if (!resident) thread.timer = setTimeout(() => thread.known || close(thread), IDLE);
  }

  function threadFor(step: Doer) {
    const thread = threads.get(step.id);
    if (thread?.run || threads.values().filter(({ id, run }) => run && !addresses.waits(id)).toArray().length >= THREADS) return;
    if (thread?.request === step.def.request) return thread;
    if (thread) close(thread);
    return launch(step);
  }

  function post(thread: Thread, run: Errand<Doer>, patience: Task["patience"] = "still") {
    const { step, tick, hz, began, fresh, value, media } = run;
    thread.port.postMessage({ id: step.id, entry: step.entry, call: step.call, tick, hz, began, value, media, patience, heard: !!watch.waits, fresh, again: run.again, read: step.entry && (step as Step).media.reads.read, number: run.number, mode: run.mode, stamps: addresses.stampsOf(step.id) } satisfies Task);
    clearTimeout(thread.timer);
    thread.run = run;
    run.seen = run.posted = clocks.wall();
    run.thread = thread;
  }

  function pump() {
    for (const run of waiting) {
      const thread = threadFor(run.step);
      if (!thread) continue;
      waiting.delete(run);
      post(thread, run);
    }
  }

  function result({ step, job, handles, posted }: Pick<Errand<Doer>, "step" | "job" | "handles" | "posted">, reply: Reply) {
    if (probe.on && posted) probe.count("background", step.id, clocks.wall() - posted);
    let fault = reply.error, value = emptyOutputs(step.outputs), state: unknown = job?.previous?.state ?? null, error: string | undefined;
    try {
      if (!fault) {
        const [returned, saved] = (reply.opened ?? unpack(reply, handles)).value as readonly [unknown, unknown];
        value = outputs(step, returned);
        state = freezeTree(saved);
        ({ fault, sentence: error } = reply);
      }
    } catch (cause) {
      fault = trace(cause);
    }
    return { value, fault, error, state };
  }

  const stamped = () => ({ start: addresses.radio.start(), number: ++serial, reads: new Map<string, string>(), seen: clocks.wall() });

  function request(step: Doer, inputs: Results | null, previous?: Memory | null) {
    return pack([inputs, step.def.background ? !!previous : previous], { sends: true, numberOf });
  }

  function start(job: Job, values: Wanted, run: Pick<Errand, "job" | "previous" | "again"> = { job, previous: job.previous }) {
    let packed: Pick<Errand, "value" | "media" | "handles"> & { readonly error?: string; readonly passing?: Passes };
    clocks.enter(values);
    try {
      packed = request(values.step, values.inputs, run.previous);
    } catch (error) {
      packed = { error: trace(error), passing: troubleOf(error).passing };
    } finally { clocks.leave(); }
    addresses.begun(job.id);
    run.again ||= job.again;
    job.again = false;
    job.from = undefined;
    const errand: Errand = job.run = job.last = Object.assign(run, values, packed, stamped(), { read: new Reading(values.step.media.reads.names), fresh: !!job.made && !job.made.step.media.reads.fits(job.made.step.values, values.step.values) });
    jobs.set(job.id, job);
    if (!packed.error) return waiting.add(errand);
    waiting.delete(errand);
    hears(errand, values.step.media.reads.names);
    conclude(errand, packed);
  }

  function conclude(run: Errand<Doer> | undefined, reply: Reply) {
    if (run?.job && !run.cancelled) {
      const { job, step, inputs } = run as Errand & { readonly job: Job }, late = reply.passing === "late";
      const { value, fault, error, state: held } = result(run, reply), state = fault && run.report && !step.spread.length ? Object.freeze({ ...held as Results | null, ...run.report }) : held;
      job.run = undefined;
      step.media.remembers ||= !!reply.remembers;
      if (!late && run.read) step.media.reads.take(run.read.read);
      if (!late && run.posted) job.previous = { inputs, outputs: value, state };
      job.late = late ? fault ?? "" : undefined;
      job.result = late ? { late } : { value, error: pictures.failedIn(value, step.id)?.message ?? fault ?? error, previous: job.previous };
      job.made = { step, inputs };
      job.joined = reply.opened?.joined;
      addresses.over(job.id, run.number);
      if (!late) {
        addresses.saw(job.id, reply.until?.files, reply.until?.paths);
        Object.assign(job, { due: reply.until?.due, from: run.seen });
      }
      if (reply.error && !reply.passing) addresses.lost(job.id);
      if (reply.passing) repeat(job, run.again);
      if (!late) job.limit = Math.max(HANGS, 4 * (clocks.wall() - (run.posted ?? clocks.wall())));
    }
    pump();
  }

  function repeat(job: Job, asked?: boolean) {
    job.last = undefined;
    job.again ||= asked;
  }

  function again(id: string) {
    const job = jobs.get(id);
    if (job) repeat(job, true);
  }

  function cancel(run: Errand) {
    const { job, thread } = run, start = clocks.wall();
    run.cancelled = true;
    if (job) {
      job.run = undefined;
      job.again ||= run.again;
    }
    if (waiting.delete(run) || !thread) return;
    thread.tell("abort");
    const starved = thread.starved();
    setTimeout(function stop() {
      if (thread.run !== run) return;
      const more = Math.max(starved(), thread.native() || run.heeds ? Math.max(start, run.wrote ?? 0) + LAST_GRACE - clocks.wall() : 0);
      if (more >= TRIFLE) return setTimeout(stop, more);
      release(thread, true);
      pump();
    }, GRACE);
  }

  const edited = ({ step: a, read }: Errand, b: Step) => a !== b && !((read ?? a.media.reads).fits(a.values, b.values) && sameValue(a.bindings, b.bindings));
  function same(a: Errand, b: Paired) {
    const { asked, media } = b.step, reads = a.read ?? media.reads;
    return (a.inputs === b.inputs || Object.keys(b.inputs).every(name => !b.step.parts.has(name) && reads.idle(asked[name]) || sameValue(a.inputs[name], b.inputs[name]))) &&
      (a.step === b.step || reads.fits(a.step.values, b.step.values) && sameValue(a.step.def.connected, b.step.def.connected));
  }

  function want(job: Job, values: Wanted) {
    const { run } = job;
    if (job.last && same(job.last, values)) {
      if (run) run.outdated = undefined;
    } else if (!run || waiting.has(run)) {
      start(job, values, run);
    } else if (values.step.def.restart.some(key => !sameValue(run.inputs[key], values.inputs[key]))) {
      cancel(run);
      start(job, values);
    } else if (!values.step.media.remembers && run.thread) {
      run.outdated ??= { since: clocks.wall(), starved: run.thread.starved() };
      const { limit = HANGS } = job, { outdated } = run, most = edited(run, values.step) ? PATIENCE : limit;
      let waited = clocks.wall() - outdated.since;
      if (waited >= most) {
        const starved = outdated.starved();
        outdated.since += starved;
        waited -= starved;
      }
      if (waited < most) return;
      if (waited >= limit) job.limit = 2 * limit;
      cancel(run);
      start(job, values);
    }
  }

  function busy(step: Step | undefined, sample?: Sample) {
    if (!step || !sample || sample.refused || !step.def.background && !sample.job) return false;
    const { job, inputs = {} } = sample;
    return !job?.last || !!job.run || !!job.result || !same(job.last, { step, inputs });
  }

  const report = (sample?: Sample) => sample?.job?.run?.report;

  function follow(time: number | null | undefined, progress: Progress) {
    const plays = time == null || time !== moment;
    moment = time;
    for (const job of jobs.values()) {
      const { id, run, due, from } = job, heeds = run?.heeds && run;
      if (heeds && addresses.moved(id, heeds.seen, heeds.reads)) {
        cancel(heeds);
        repeat(job, false);
        progress.io_changed = true;
      }
      if (run || from === undefined) continue;
      const wait = plays && due != null ? due - clocks.now() : Infinity;
      if (wait <= 0 || addresses.moved(id, from)) {
        job.from = undefined;
        repeat(job, false);
        progress.io_changed = true;
        continue;
      }
      if (wait < Infinity) progress.look = Math.min(progress.look ?? Infinity, wait / 1000);
    }
  }

  const running = () => jobs.values().filter(({ id, run }) => run && !addresses.waits(id)).toArray().length;
  const waits = ({ run, late, owed = -Infinity }: Job) => !!run && (!!run.thread?.waits() || late !== undefined && clocks.wall() - owed < LONGEST);
  const isLate = (job?: Job) => !!job && (job.late !== undefined || waits(job));
  function owes() {
    const owing = jobs.values().filter(({ run, late }) => !run && late !== undefined).toArray();
    for (const job of owing) Object.assign(job, { result: undefined, owed: clocks.wall() });
    return owing.length > 0;
  }
  const unfinished = (busy?: string | null) => jobs.values().filter(({ id, run, result }) => result || run && !addresses.waits(id) && !(id === busy && run.report != null)).toArray().length;

  function drop(job: Job) {
    jobs.delete(job.id);
    if (job.run) cancel(job.run);
  }

  function sync(plan?: Plan, { samples, observed, previews }: Partial<Pick<State, "samples" | "observed" | "previews">> = {}) {
    steps = plan ? plan.values().filter(step => step.def.background || step.def.heavy).toArray() : [];
    for (const job of jobs.values()) if (![samples, observed, previews].some(seen => seen?.get(job.id)?.job === job)) drop(job);
    for (const thread of threads.values()) {
      const free = !thread.run || thread.run.cancelled && thread.native() && !thread.run.heeds;
      if (free && plan?.get(thread.id)?.def.request !== thread.request) close(thread);
    }
  }

  function deliver(live: Simulation, exact: boolean) {
    const done = jobs.values().filter(job => job.result).toArray();
    if (!done.length) return false;
    const { state } = live, samples = new Map(state.samples), observed = new Map(state.observed ?? state.previews ?? samples);
    const stuck = done.find(({ late }) => late !== undefined);
    if (exact && stuck) {
      stuck.result = undefined;
      throw stuckAt(live.plan.get(stuck.id), stuck.late);
    }
    for (const job of done) {
      const { result, made } = job, ports = live.plan.get(job.id)?.outputs;
      if (result?.value && made && ports) try {
        for (const seen of [samples, observed]) {
          const last = seen.get(job.id);
          if (last?.job === job) seen.set(job.id, { ...last, ...result, value: Object.freeze(kept(portioned(ports, items.carried(made.step, result.value, made.inputs, last.inputs ?? {})), last.value)) });
        }
      } catch (error) {
        if (exact || troubleOf(error).passing !== "late") throw error;
        continue;
      }
      job.result = undefined;
    }
    live.state = { ...state, samples, observed };
    return true;
  }

  function advance(live: Simulation, time: number | null | undefined, options: Options) {
    if (!steps.length) return live.advance(time, options);
    const mode = addresses.mode(), delivered = deliver(live, mode !== "live");
    const batch = live.advance(time, {
      ...options,
      committed: samples => steps.some(step => {
        const sample = samples.get(step.id), job = sample?.job;
        return !!job && !job.run && !(job.last && same(job.last, { step, inputs: sample?.inputs ?? {} }));
      }),
    });
    const { state, progress } = batch, { samples, observed = samples, tick } = state;
    live.state = state;
    follow(time, progress);
    each(steps, step => {
      const sample = observed.get(step.id);
      if (!sample || sample.refused) return;
      const old = jobs.get(step.id), job: Job = sample.job ?? { id: step.id };
      if (step.def.heavy && !sample.job) {
        if (old) drop(old);
        return;
      }
      if (!sample.job) samples.set(step.id, Object.assign(sample, { job }));
      try {
        want(job, { step, inputs: sample.inputs ?? {}, tick, hz: live.hz, began: live.began, mode });
      } catch (error) {
        if (!live.blame(error)) throw error;
      }
    });
    pictures.flush();
    pump();
    progress.io_changed ||= reported;
    reported = false;
    if (delivered && !progress.steps) {
      state.edited = progress.io_changed = true;
      progress.next ??= (tick + 1) / live.hz;
    }
    progress.running = unfinished(live.busy);
    if (steps.some(step => step.def.background && !observed.has(step.id) || busy(step, observed.get(step.id)))) {
      progress.next ??= (tick + 1) / live.hz;
    }
    return batch;
  }

  function wait(step: Doer, inputs: Results | null, clock: Clock, draft: Draft, previous?: Memory | null): Results {
    for (const thread of threads.values()) if (thread.run) release(thread, true);
    const run: Errand<Doer> = { step, inputs: inputs ?? {}, previous, ...clock, mode: addresses.mode(), ...stamped(), fresh: draft.fresh, cancelled: true, ...request(step, inputs, previous) };
    if ("media" in step) run.read = (step as Step).media.reads;
    pictures.flush();
    const thread = threadFor(step) as Thread;
    Atomics.store(thread.flag, 0, 0);
    watch.awaited = thread.starved();
    post(thread, run, "export");
    setImmediate(() => {
      if (thread.run === run) release(thread, true);
    });
    let reply: Reply | undefined;
    while (!reply) {
      Atomics.wait(thread.flag, 0, 0, addresses.working() ? GLANCE : undefined);
      Atomics.store(thread.flag, 0, 0);
      addresses.gather();
      do {
        reply = thread.take();
        if (reply?.asks) addresses.hear(thread, run, reply);
        if (reply?.look !== undefined) answered(thread, reply);
        if (reply?.read !== undefined && run.read) hears(run, [reply.read]);
      } while (reply && (reply.asks || reply.look !== undefined || "report" in reply || reply.read !== undefined));
    }
    if (!reply.error) reply.opened = unpack(reply, run.handles, undefined, distantIn(thread));
    know(thread, reply);
    release(thread, reply.fatal);
    addresses.over(step.id);
    const { value, fault, error, state } = result(run, reply);
    if (reply.until) draft.effects = { files: new Map(reply.until.files), paths: reply.until.paths && new Set(reply.until.paths), due: reply.until.due ?? undefined };
    if (reply.passing === "late") throw { message: fault ?? "", passing: "late" } satisfies Fault;
    for (const [, text] of reply.warned ?? []) warned.push([step.id, text]);
    if (reply.readFault) throw new Retold(reply.readFault.message, reply.readFault.by);
    if (fault && !reply.fault) throw new Retold(fault);
    Object.assign(draft, { state, error, fault });
    if ("media" in step) (step as Step).media.remembers ||= !!reply.remembers;
    return value;
  }

  async function settle(ms: number, done = () => !running()) {
    for (const end = clocks.wall() + ms; !done() && clocks.wall() < end; addresses.gather()) await Bun.sleep(1);
    return done();
  }

  async function shutdown(moving?: Simulation) {
    const retiring: string[] = [];
    if (moving) {
      const { samples, previews, observed } = moving.state;
      for (const { id, run, result } of jobs.values()) if (run || result) {
        retiring.push(id);
        for (const set of [samples, previews, observed]) set?.delete(id);
      }
    }
    sync(moving?.plan, moving?.state);
    const finished = () => !threads.values().some(({ run }) => run?.cancelled && run.heeds);
    while (!await settle(GRACE, finished)) watch.beat();
    if (moving) {
      for (const id of retiring) addresses.leave(id);
      return;
    }
    const starved = [...threads.values(), ...ending].map(thread => thread.starved());
    for (let ms = GRACE; ms >= TRIFLE; ms = Math.max(0, ...starved.map(more => more())))
      if (await settle(ms, () => !threads.size && !ending.size)) return;
  }

  function serve(port: MessagePort, reply: Say, hears?: (post: object) => boolean) {
    const numbers = new WeakMap<Show, string>();
    let memory: Memory | null = null;
    let step: Step | undefined, turn = 0, held: readonly unknown[] = [], run: { readonly controller: AbortController } | undefined, last = false, news: (() => void) | undefined, timer: ReturnType<typeof setTimeout> | undefined, sent = -Infinity;
    function flush() {
      clearTimeout(timer);
      timer = undefined;
      sent = clocks.wall();
      const send = news;
      news = undefined;
      send?.();
    }
    function leave() {
      port.close();
      setTimeout(() => process.exit(), LINGER).unref();
    }
    function numbered(show: Show) {
      let number = numbers.get(show);
      if (!number) numbers.set(show, number = crypto.randomUUID());
      return number;
    }
    const heldAt = (number: string) => held.find(show => numbers.get(show as Show) === number) as Show | undefined;
    function face({ look, turn: asked, tick, hz, began, ...parcel }: Look) {
      let timed = false, message: Reply = { passing: "late" };
      if (!run) pictures.patient("still");
      try {
        if (step && asked === turn) {
          const { value: given, handles } = unpack(parcel, held as readonly object[]), [show, ...rest] = given as readonly [Show, ...Looked];
          const { value, media } = pack(draw(step, show, rest, { tick, hz, began }, () => { timed = true; }), { known: handles, cuts: true });
          message = { value, media };
        }
      } catch (error) {
        const { passing } = troubleOf(error);
        message = passing === "late" ? { passing } : { error: trace(error) };
      }
      if (!run) pictures.rest();
      reply({ ...message, look, timed });
    }
    function end(message: Reply) {
      if (timer) flush();
      clocks.leave();
      reply(message);
      run = undefined;
      if (last) leave();
    }
    function stray(error: unknown) {
      if (run) end({ error: trace(error), fatal: true });
      else console.error(error);
    }
    process.on("uncaughtException", stray);
    process.on("unhandledRejection", stray);
    process.prependListener("exit", code => {
      if (run) end({ error: "The code ended its own process with code " + code, fatal: true });
    });
    port.onmessage = async ({ data: task }: { readonly data: Task | Look | "abort" | "end" }) => {
      if (task === "abort") return run?.controller.abort();
      if (task === "end") {
        last = true;
        return run || leave();
      }
      if (hears?.(task)) return;
      if ("look" in task) return face(task);
      const current = run = { controller: new AbortController() };
      let message: Reply, draft: Draft | undefined;
      try {
        pictures.patient(task.patience);
        watch.run = { kept: watch.run?.kept };
        watch.hear(task.heard);
        const { value: given, handles } = unpack(task, undefined, undefined, heldAt), [inputs, prior] = given as readonly [Results, Memory | boolean | null];
        const previous = typeof prior === "boolean" ? prior ? memory : null : prior;
        const received = kept({ ...freezeTree(inputs) }, previous?.inputs);
        draft = {
          signal: run.controller.signal, state: previous?.state ?? null, again: task.again, fresh: task.again || task.fresh, film: task.patience === "export" ? { tick: task.tick, hz: task.hz } : null,
          heard: read => reply({ read }),
          read: task.read,
          report(value) {
            if (run !== current) return;
            news = () => {
              const packed = pack(value, { known: handles, cuts: true });
              reply({ report: true, value: packed.value, media: packed.media });
            };
            const rest = sent + REPORTS - clocks.wall();
            if (rest <= 0) flush();
            else timer ??= setTimeout(flush, rest);
          },
        };
        clocks.enter(task);
        const returned = Object.freeze(kept(await perform(task, received, previous, draft), previous?.outputs));
        step = draft.step;
        const local = step?.def.background;
        const face = !step?.def.background || step.def.display || Object.keys(step.def.actions).length;
        const { value, media, handles: all } = pack([returned, face ? draft.state : null], { known: handles, cuts: true, numberOf: numbered });
        if (local && !current.controller.signal.aborted) memory = { inputs: received, outputs: returned, state: draft.state };
        held = holding(all) ? all : [];
        message = { value, media, turn: ++turn, passing: !!draft.effects?.passing, fault: draft.fault, sentence: draft.error, remembers: draft.runner?.media.remembers };
      } catch (error) {
        message = error instanceof Retold && error.failed && error.by !== draft?.step?.id && draft?.step
          ? { value: [emptyOutputs(draft.step.outputs), null] }
          : { error: trace(error), passing: troubleOf(error).passing };
        if (draft?.step?.def.background && !current.controller.signal.aborted && message.passing !== "late")
          memory = { inputs: draft.inputs ?? {}, outputs: emptyOutputs(draft.step.outputs), state: draft.state };
      }
      pictures.rest();
      const { readFault, proofs = new Set<object>(), kept: retained = new Set<object>() } = watch.run ?? {};
      watch.run = { kept: message.passing === "late" ? retained.union(proofs) : proofs };
      if (run === current) end({ ...message, readFault, until: draft && items.untilOf(draft.effects), warned: warned.splice(0) });
    };
  }

  return { sync, advance, again, busy, report, wait, isLate, owes, stand: (ms: number) => settle(ms, () => !jobs.values().some(waits)), settle, shutdown, serve };
};
