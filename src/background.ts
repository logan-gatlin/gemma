import type { Options, Progress } from "./simulation.ts";
import type { Clock, Doer, Draft, Errand, Fault, Given, Io, Items, Job, Media, Memory, Passes, Pictures, Plan, Reply, Results, Sample, Say, Simulation, State, Step, Steps, Thread, Values, Wanted } from "./types.ts";

interface Task extends Pick<Doer, "id" | "entry" | "call">, Pick<Errand, "tick" | "hz" | "value" | "media" | "fresh" | "again"> { readonly patience: Parameters<Pictures["patient"]>[0]; readonly heard: boolean }
interface File { readonly stamp: string; at: number; readonly since: number; readonly first: number }
interface Surroundings extends Pick<Values, "sameValue" | "emptyOutputs" | "portioned" | "trace" | "kept">, Pick<Media, "pack" | "unpack" | "opening" | "pictures">, Pick<Given, "clocks" | "probe" | "Retold" | "troubleOf" | "spawn" | "disk" | "watch"> {
  readonly io: Io; readonly items: Items; readonly each: Steps["each"]; readonly stuckAt: Steps["stuckAt"]; readonly freezeTree: Given["lists"]["freezeTree"]; readonly warned: Steps["warned"];
  outputs(step: Pick<Doer, "def" | "outputs"> & { readonly spread?: Step["spread"] }, value: unknown): Results; perform(task: Task, inputs: Results, previous: Memory | null, draft: Draft): Results | Promise<Results>;
}
type Paired = Pick<Wanted, "step" | "inputs">;

export default (api: Surroundings) => {
  "use strict";
  const { io, clocks, probe, sameValue, emptyOutputs, portioned, outputs, freezeTree, trace, troubleOf, Retold,
    pack, unpack, opening, perform, spawn, each, pictures, items, disk, kept, watch, warned, stuckAt } = api;
  const THREADS = 8;
  const IDLE = 30_000;
  const GRACE = 100, TRIFLE = 10;
  const BUDGET = watch.budget || 2_000;
  const PATIENCE = BUDGET / 2;
  const HANGS = 2.5 * BUDGET;
  const NATIVE_GRACE = 10_000;
  const LINGER = 60_000, LONGEST = 90_000;
  const REPORTS = 16;
  const ROUND = 1_000, SETTLED = 100, RESTLESS = 2_000, GLANCE = 20, BATCH = 64;

  const threads = new Map<string, Thread>();
  const ending = new Set<Thread>();
  const waiting = new Set<Errand>();
  const jobs = new Map<string, Job>();
  const seen = new Map<string, File>();
  let steps: readonly Step[] = [], reported = false, looking = false, looked = -Infinity, unsure = false, news = false, moment: number | null | undefined;

  function close(thread: Thread) {
    if (threads.get(thread.id) === thread) threads.delete(thread.id);
    clearTimeout(thread.timer);
    thread.run = undefined;
    if (thread.native()) ending.add(thread);
    thread.stop();
  }

  function open(run: Errand<Doer>, reply: Reply) {
    const work = reply.error || run.cancelled ? null : opening(reply, run.handles, run.job?.joined);
    pump();
    (function next() {
      try {
        const step = run.cancelled ? undefined : work?.next();
        if (step && !step.done) return setImmediate(next);
        reply.opened = step?.value;
      } catch (error) {
        reply.error = trace(error);
      }
      conclude(run, reply);
    })();
  }

  function launch({ id, def }: Doer) {
    const thread: Thread = { id, request: def.request, ...(spawn as Exclude<typeof spawn, false | undefined>)([def.request], () => {
      ending.delete(thread);
      if (threads.get(id) !== thread) return;
      const { run } = thread;
      threads.delete(id);
      clearTimeout(thread.timer);
      conclude(run, { error: "The code ended its own thread" });
    }) };
    thread.port.onmessage = ({ data }: { readonly data: Reply }) => {
      if (data.connect) return thread.connect?.(data);
      const { run } = thread;
      if (threads.get(id) !== thread || !run) return;
      if (data.read !== undefined) return (run as Errand).step.media.reads.note(data.read, (run as Errand).step.values[data.read]);
      if ("report" in data) {
        run.report = freezeTree(data.report);
        reported ||= !run.cancelled;
        return;
      }
      release(thread, data.fatal || !!run.cancelled && !thread.native());
      open(run, data);
    };
    threads.set(id, thread);
    return thread;
  }

  function release(thread: Thread, broken?: boolean) {
    thread.run = undefined;
    if (broken) return close(thread);
    thread.timer = setTimeout(close, IDLE, thread);
  }

  function threadFor(step: Doer) {
    const thread = threads.get(step.id);
    if (thread?.run || threads.values().filter(thread => thread.run).toArray().length >= THREADS) return;
    if (thread?.request === step.def.request) return thread;
    if (thread) close(thread);
    return launch(step);
  }

  function post(thread: Thread, run: Errand<Doer>, patience: Task["patience"] = "still") {
    const { step, tick, hz, fresh, value, media } = run;
    thread.port.postMessage({ id: step.id, entry: step.entry, call: step.call, tick, hz, value, media, patience, heard: !!watch.waits, fresh, again: run.again });
    clearTimeout(thread.timer);
    thread.run = run;
    Object.assign(run, { thread, posted: clocks.wall() });
  }

  function pump() {
    for (const run of waiting) {
      const thread = threadFor(run.step);
      if (!thread) continue;
      waiting.delete(run);
      post(thread, run);
    }
  }

  function result({ step, previous, handles, posted }: Pick<Errand<Doer>, "step" | "previous" | "handles" | "posted">, reply: Reply) {
    if (probe.on && posted) probe.count("background", step.id, clocks.wall() - posted);
    let { error } = reply, value = emptyOutputs(step.outputs), state: unknown = previous?.state ?? null;
    try {
      if (!error) {
        const [returned, saved, fault] = (reply.opened ?? unpack(reply, handles)).value as readonly [unknown, unknown, string | null];
        value = outputs(step, returned);
        state = freezeTree(saved);
        error = fault;
      }
    } catch (cause) {
      error = trace(cause);
    }
    return { value, error, state };
  }

  function start(job: Job, values: Wanted, run: Pick<Errand, "job" | "previous" | "again"> = { job, previous: job.previous }) {
    let packed: Pick<Errand, "value" | "media" | "handles"> & { readonly error?: string; readonly passing?: Passes };
    clocks.enter(values.tick, values.hz);
    try {
      packed = pack([values.inputs, run.previous], { sends: true });
    } catch (error) {
      packed = { error: trace(error), passing: troubleOf(error).passing };
    }
    clocks.leave();
    run.again ||= job.again;
    job.again = false;
    job.until = undefined;
    const errand: Errand = job.run = job.last = Object.assign(run, values, packed, { fresh: !!job.made && !job.made.step.media.reads.fits(values.step.values) });
    jobs.set(job.id, job);
    if (!packed.error) return waiting.add(errand);
    waiting.delete(errand);
    conclude(errand, packed);
  }

  function conclude(run: Errand<Doer> | undefined, reply: Reply) {
    if (run?.job && !run.cancelled) {
      const { job, step, inputs } = run as Errand & { readonly job: Job }, late = reply.passing === "late";
      const { value, error, state } = result(run, reply);
      job.run = undefined;
      job.late = late ? error ?? "" : undefined;
      job.result = late ? { late } : { value, error };
      job.made = { step, inputs };
      job.joined = reply.opened?.joined;
      job.until = reply.until && !late ? { ...reply.until, from: clocks.wall() } : undefined;
      if (!late) job.told = step.spread.length ? state : freezeTree(reply.told ?? null);
      if (reply.passing) repeat(job, run.again);
      if (!late) job.limit = Math.max(HANGS, 4 * (clocks.wall() - (run.posted ?? clocks.wall())));
      if (!late && (step.def.remembers || step.spread.length) && run.posted)
        job.previous = Object.freeze({ inputs, outputs: value, config: step.values, state });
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
    const { job, thread } = run;
    run.cancelled = true;
    if (job) {
      job.run = undefined;
      job.again ||= run.again;
    }
    if (waiting.delete(run) || !thread) return;
    thread.port.postMessage("abort");
    const starved = thread.starved();
    setTimeout(function stop() {
      if (thread.run !== run) return;
      const more = starved();
      if (more >= TRIFLE) return setTimeout(stop, more);
      release(thread, true);
      pump();
    }, thread.native() ? NATIVE_GRACE : GRACE);
  }

  const edited = (a: Step, b: Step) => a !== b && !(a.media.reads.fits(b.values) && sameValue(a.bindings, b.bindings));
  const same = (a: Paired, b: Paired) => sameValue(a.inputs, b.inputs) && (a.step === b.step ||
    a.step.media.reads.fits(b.step.values) && sameValue(a.step.def.connected, b.step.def.connected));

  function want(job: Job, values: Wanted) {
    const { run } = job;
    if (job.last && same(job.last, values)) {
      if (run) run.outdated = undefined;
    } else if (!run || waiting.has(run)) {
      start(job, values, run);
    } else if (values.step.def.restart.some(key => !sameValue(run.inputs[key], values.inputs[key]))) {
      cancel(run);
      start(job, values);
    } else if (!values.step.def.remembers && run.thread) {
      run.outdated ??= { since: clocks.wall(), starved: run.thread.starved() };
      const { limit = HANGS } = job, { outdated } = run, most = edited(run.step, values.step) ? PATIENCE : limit;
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

  function report(step: Step | undefined, sample?: Sample) {
    const { run, told = null } = sample?.job ?? {};
    return run?.report ?? (told && step?.spread.length ? items.toldBy(step, told) : told);
  }

  const settled = ({ since, first }: Pick<File, "since" | "first">, now: number) => now - since >= SETTLED || since - first >= RESTLESS;

  async function look(paths: ReadonlySet<string>) {
    looking = true;
    for (const path of seen.keys()) if (!paths.has(path)) seen.delete(path);
    const all = [...paths];
    for (let i = 0; i < all.length; i += BATCH) await Promise.all(all.slice(i, i + BATCH).map(async path => {
      const stamp = await disk.look(path), at = clocks.wall(), old = seen.get(path);
      if (old?.stamp === stamp) old.at = at;
      else seen.set(path, { stamp, at, since: at, first: old && !settled(old, at) ? old.first : at });
    }));
    looked = clocks.wall();
    looking = false;
    news = true;
  }

  function moved({ files, from }: NonNullable<Job["until"]>) {
    const now = clocks.wall();
    let found = false;
    for (const [path, stamp] of files) {
      const file = seen.get(path);
      if (!file || file.at <= from || file.stamp === stamp) continue;
      found ||= settled(file, now);
      unsure = true;
    }
    return found;
  }

  function follow(time: number | null | undefined, progress: Progress) {
    const plays = time == null || time !== moment, waits: number[] = [], paths = new Set<string>();
    moment = time;
    if (news) unsure = false;
    for (const job of jobs.values()) {
      const { until } = job;
      if (!until) continue;
      if (plays && until.due !== null && until.due <= clocks.now() || news && moved(until)) {
        repeat(job, false);
        progress.io_changed = true;
        continue;
      }
      if (plays && until.due !== null) waits.push(until.due - clocks.now());
      for (const [path] of until.files) paths.add(path);
    }
    news = false;
    if (paths.size) {
      const wait = looked + (unsure ? SETTLED : ROUND) - clocks.wall();
      if (!looking && wait <= 0) look(paths);
      waits.push(looking ? GLANCE : wait);
    }
    if (waits.length) progress.look = Math.max(0, Math.min(...waits)) / 1000;
  }

  const running = () => jobs.values().reduce((count, job) => count + (job.run ? 1 : 0), 0);
  const waits = ({ run, late, owed = -Infinity }: Job) => !!run && (!!run.thread?.waits() || late !== undefined && clocks.wall() - owed < LONGEST);
  const isLate = (job?: Job) => !!job && (job.late !== undefined || waits(job));
  function owes() {
    const owing = jobs.values().filter(({ run, late }) => !run && late !== undefined).toArray();
    for (const job of owing) Object.assign(job, { result: undefined, owed: clocks.wall() });
    return owing.length > 0;
  }
  const unfinished = (busy?: string | null) => jobs.values().filter(({ id, run, result }) => result || run && !(id === busy && run.report != null)).toArray().length;

  function drop(job: Job) {
    jobs.delete(job.id);
    if (job.run) cancel(job.run);
  }

  function sync(plan?: Plan, { samples, observed, previews }: Partial<Pick<State, "samples" | "observed" | "previews">> = {}) {
    steps = plan ? plan.values().filter(step => step.def.background || step.def.heavy).toArray() : [];
    for (const job of jobs.values()) if (![samples, observed, previews].some(seen => seen?.get(job.id)?.job === job)) drop(job);
    for (const thread of threads.values()) {
      const free = !thread.run || thread.run.cancelled && thread.native();
      if (free && plan?.get(thread.id)?.def.request !== thread.request) close(thread);
    }
  }

  function deliver(live: Simulation, exact?: boolean) {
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
          if (last?.job === job) seen.set(job.id, { ...last, ...result, stood: { inputs: made.inputs, value: portioned(ports, result.value) },
            value: Object.freeze(kept(portioned(ports, items.carried(made.step, result.value, made.inputs, last.inputs ?? {})), last.value)) });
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
    if (!steps.length) return io.advance(live, time, options);
    const delivered = deliver(live, options.exact);
    const batch = io.advance(live, time, {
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
      want(job, { step, inputs: sample.inputs ?? {}, tick, hz: live.hz });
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
    const run: Errand<Doer> = { step, inputs: inputs ?? {}, previous, tick: clock.tick, hz: clock.simulationHz, fresh: draft.fresh, cancelled: true, ...pack([inputs, previous], { sends: true }) };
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
      Atomics.wait(thread.flag, 0, 0);
      Atomics.store(thread.flag, 0, 0);
      do reply = thread.take(); while (reply && ("report" in reply || reply.read !== undefined));
    }
    release(thread, reply.fatal);
    const { value, error, state } = result(run, reply);
    if (reply.passing === "late") throw { message: error ?? "", passing: "late" } satisfies Fault;
    for (const [, text] of reply.warned ?? []) warned.push([step.id, text]);
    if (error) throw new Retold(error);
    draft.state = state;
    draft.timed = reply.timed;
    draft.due = reply.until?.due ?? undefined;
    return value;
  }

  async function settle(ms: number, done = () => !running()) {
    for (const end = clocks.wall() + ms; !done() && clocks.wall() < end;) await Bun.sleep(1);
    return done();
  }

  async function shutdown() {
    sync();
    const starved = [...threads.values(), ...ending].map(thread => thread.starved());
    for (let ms = GRACE; ms >= TRIFLE; ms = Math.max(0, ...starved.map(more => more())))
      if (await settle(ms, () => !threads.size && !ending.size)) return;
  }

  function serve(port: MessagePort, reply: Say) {
    let run: { readonly controller: AbortController } | undefined, last = false, news: unknown, timer: ReturnType<typeof setTimeout> | undefined, sent = -Infinity;
    function flush() {
      clearTimeout(timer);
      timer = undefined;
      sent = clocks.wall();
      reply({ report: news });
    }
    function leave() {
      port.close();
      setTimeout(() => process.exit(), LINGER).unref();
    }
    function end(message: Reply) {
      run = undefined;
      clearTimeout(timer);
      timer = undefined;
      reply({ ...message, timed: clocks.leave() });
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
    port.onmessage = async ({ data: task }: { readonly data: Task | "abort" | "end" }) => {
      if (task === "abort") return run?.controller.abort();
      if (task === "end") {
        last = true;
        return run || leave();
      }
      const current = run = { controller: new AbortController() };
      let message: Reply, draft: Draft | undefined;
      try {
        pictures.patient(task.patience);
        watch.run = { kept: watch.run?.kept };
        watch.hear(task.heard);
        const { value: given, handles } = unpack(task), [inputs, previous] = given as readonly [Results, Memory | null];
        draft = {
          signal: run.controller.signal, state: previous?.state ?? null, again: task.again, fresh: task.again || task.fresh, film: task.patience === "export" ? { tick: task.tick, hz: task.hz } : null,
          heard: read => reply({ read }),
          report(value: unknown) {
            if (run !== current) return;
            news = value;
            const rest = sent + REPORTS - clocks.wall();
            if (rest <= 0) flush();
            else timer ??= setTimeout(flush, rest);
          },
        };
        clocks.enter(task.tick, task.hz);
        const returned = await perform(task, freezeTree(inputs), freezeTree(previous), draft);
        const { value, media } = pack([returned, draft.state, draft.fault ?? null], { known: handles, cuts: true });
        message = { value, media, passing: !!draft.passing };
      } catch (error) {
        message = { error: trace(error), passing: troubleOf(error).passing };
      }
      pictures.rest();
      const { proofs = new Set<object>(), kept = new Set<object>() } = watch.run ?? {};
      watch.run = { kept: message.passing === "late" ? kept.union(proofs) : proofs };
      if (run === current) end({ ...message, told: draft?.told, until: draft && items.untilOf(draft), warned: warned.splice(0) });
    };
  }

  return { sync, advance, again, busy, report, wait, isLate, owes, stand: (ms: number) => settle(ms, () => !jobs.values().some(waits)), settle, shutdown, serve };
};
