export default (api) => {
  "use strict";
  const { io, clocks, probe, sameValue, emptyOutputs, portioned, outputs, freezeTree, trace, Retold,
    pack, unpack, opening, perform, spawn, each, pictures, items, disk, kept, watch, warned } = api;
  const THREADS = 8;
  const IDLE = 30_000;
  const GRACE = 100, TRIFLE = 10;
  const BUDGET = watch.budget || 2_000;
  const PATIENCE = BUDGET / 2;
  const HANGS = 2.5 * BUDGET;
  const NATIVE_GRACE = 10_000;
  const LINGER = 60_000;
  const REPORTS = 16;
  const ROUND = 1_000, SETTLED = 100, RESTLESS = 2_000, GLANCE = 20, BATCH = 64;

  const threads = new Map();
  const ending = new Set();
  const waiting = new Set();
  const jobs = new Map();
  const seen = new Map();
  let steps = [], reported = false, looking = false, looked = -Infinity, unsure = false, news = false, moment;

  function close(thread) {
    if (threads.get(thread.id) === thread) threads.delete(thread.id);
    clearTimeout(thread.timer);
    thread.run = undefined;
    if (thread.native()) ending.add(thread);
    thread.stop();
  }

  function open(run, reply) {
    const work = reply.error || run.cancelled ? null : opening(reply, run.handles, run.job.joined);
    pump();
    (function next() {
      try {
        const { done, value } = run.cancelled || !work ? { done: true } : work.next();
        if (!done) return setImmediate(next);
        reply.opened = value;
      } catch (error) {
        reply.error = trace(error);
      }
      conclude(run, reply);
    })();
  }

  function launch({ id, def }) {
    const thread = { id, request: def.request, ...spawn([def.request], () => {
      ending.delete(thread);
      if (threads.get(id) !== thread) return;
      const { run } = thread;
      threads.delete(id);
      clearTimeout(thread.timer);
      conclude(run, { error: "The code ended its own thread" });
    }) };
    thread.port.onmessage = ({ data }) => {
      if (data.connect) return thread.connect(data);
      const { run } = thread;
      if (threads.get(id) !== thread || !run) return;
      if ("report" in data) {
        run.report = freezeTree(data.report);
        reported ||= !run.cancelled;
        return;
      }
      release(thread, data.fatal || run.cancelled && !thread.native());
      open(run, data);
    };
    threads.set(id, thread);
    return thread;
  }

  function release(thread, broken) {
    thread.run = undefined;
    if (broken) return close(thread);
    thread.timer = setTimeout(close, IDLE, thread);
  }

  function threadFor(step) {
    const thread = threads.get(step.id);
    if (thread?.run || threads.values().filter(thread => thread.run).toArray().length >= THREADS) return;
    if (thread?.request === step.def.request) return thread;
    if (thread) close(thread);
    return launch(step);
  }

  function post(thread, run, patience = "thread") {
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

  function result({ step, previous, handles, posted }, reply) {
    if (probe.on && posted) probe.count("background", step.id, clocks.wall() - posted);
    let { error } = reply, value = emptyOutputs(step.outputs), state = previous?.state ?? null;
    try {
      if (!error) {
        const [returned, saved, fault] = (reply.opened ?? unpack(reply, handles)).value;
        value = outputs(step, returned);
        state = freezeTree(saved);
        error = fault;
      }
    } catch (cause) {
      error = trace(cause);
    }
    return { value, error, state };
  }

  function start(job, values, run = { job, previous: job.previous }) {
    let packed;
    clocks.enter(values.tick, values.hz);
    try {
      packed = pack([values.inputs, run.previous], { sends: true });
    } catch (error) {
      packed = { error: trace(error), passing: error?.passing };
    }
    clocks.leave();
    run.again ||= job.again;
    job.again = false;
    job.until = undefined;
    job.run = job.last = Object.assign(run, values, packed);
    jobs.set(job.id, job);
    if (!packed.error) return waiting.add(run);
    waiting.delete(run);
    conclude(run, packed);
  }

  function conclude(run, reply) {
    if (run && !run.cancelled) {
      const { job, step, inputs } = run, late = reply.passing === "late";
      const { value, error, state } = result(run, reply);
      job.run = undefined;
      job.result = late ? { late } : { value, error };
      job.made = { step, inputs };
      job.joined = reply.opened?.joined;
      job.until = reply.until && { ...reply.until, from: clocks.wall() };
      job.told = step.spread.length ? state : freezeTree(reply.told ?? null);
      if (reply.passing) repeat(job, run.again);
      job.limit = Math.max(HANGS, 4 * (clocks.wall() - (run.posted ?? clocks.wall())));
      if (!late && (step.def.remembers || step.spread.length) && run.posted)
        job.previous = Object.freeze({ inputs, outputs: value, config: step.config, state });
    }
    pump();
  }

  function repeat(job, asked) {
    job.last = undefined;
    job.again ||= asked;
  }

  function again(id) {
    if (jobs.has(id)) repeat(jobs.get(id), true);
  }

  function cancel(run) {
    run.cancelled = true;
    run.job.run = undefined;
    run.job.again ||= run.again;
    if (waiting.delete(run)) return;
    const { thread } = run;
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

  const edited = (a, b) => a !== b && !(sameValue(a.config, b.config) && sameValue(a.bindings, b.bindings));
  const same = (a, b) => sameValue(a.inputs, b.inputs) && (a.step === b.step ||
    sameValue(a.step.config, b.step.config) && sameValue(a.step.def.connected, b.step.def.connected));

  function want(job, values) {
    const { run } = job;
    if (job.last && same(job.last, values)) {
      if (run) run.outdated = undefined;
    } else if (!run || waiting.has(run)) {
      start(job, values, run);
    } else if (values.step.def.restart.some(key => !sameValue(run.inputs[key], values.inputs[key]))) {
      cancel(run);
      start(job, values);
    } else if (!values.step.def.remembers) {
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

  function busy(step, sample) {
    if (!sample || sample.refused || !step?.def.background && !sample.job) return false;
    const { job, inputs } = sample;
    return !job?.last || !!job.run || !!job.result || !same(job.last, { step, inputs });
  }

  function report(step, sample) {
    const { run, told = null } = sample?.job ?? {};
    return run?.report ?? (told && step.spread.length ? items.toldBy(step, told) : told);
  }

  const settled = ({ since, first }, now) => now - since >= SETTLED || since - first >= RESTLESS;

  async function look(paths) {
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

  function moved({ files, from }) {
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

  function follow(time, progress) {
    const plays = time == null || time !== moment, waits = [], paths = new Set();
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
  const unfinished = busy => jobs.values().filter(({ id, run, result }) => result || run && !(id === busy && run.report != null)).toArray().length;

  function drop(job) {
    jobs.delete(job.id);
    if (job.run) cancel(job.run);
  }

  function sync(plan, { samples, observed, previews } = {}) {
    steps = plan ? plan.values().filter(step => step.def.background || step.def.heavy).toArray() : [];
    for (const job of jobs.values()) if (![samples, observed, previews].some(seen => seen?.get(job.id)?.job === job)) drop(job);
    for (const thread of threads.values()) {
      const free = !thread.run || thread.run.cancelled && thread.native();
      if (free && plan?.get(thread.id)?.def.request !== thread.request) close(thread);
    }
  }

  function deliver(live) {
    const done = jobs.values().filter(job => job.result).toArray();
    if (!done.length) return false;
    const { state } = live, samples = new Map(state.samples), observed = new Map(state.observed ?? state.previews ?? samples);
    for (const job of done) {
      const { value, late } = job.result, { step, inputs } = job.made, ports = live.plan.get(job.id).outputs;
      for (const seen of late ? [] : [samples, observed]) {
        const last = seen.get(job.id);
        if (last?.job === job) seen.set(job.id, { ...last, ...job.result, value: Object.freeze(kept(portioned(ports, items.carried(step, value, inputs, last.inputs)), last.value)) });
      }
      job.result = undefined;
    }
    live.state = { ...state, samples, observed };
    return true;
  }

  function advance(live, time, options) {
    if (!steps.length) return io.advance(live, time, options);
    const delivered = deliver(live);
    const batch = io.advance(live, time, {
      ...options,
      committed: samples => steps.some(step => {
        const sample = samples.get(step.id), job = sample?.job;
        return job && !job.run && !(job.last && same(job.last, { step, inputs: sample.inputs }));
      }),
    });
    const { state, progress } = batch, { samples, observed = samples, tick } = state;
    live.state = state;
    follow(time, progress);
    each(steps, step => {
      const sample = observed.get(step.id);
      if (!sample || sample.refused) return;
      if (step.def.heavy && !sample.job) return jobs.has(step.id) && drop(jobs.get(step.id));
      if (!sample.job) samples.set(step.id, Object.assign(sample, { job: { id: step.id } }));
      want(sample.job, { step, inputs: sample.inputs, tick, hz: live.hz });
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

  function wait(step, inputs, clock, draft, previous) {
    for (const thread of threads.values()) if (thread.run) release(thread, true);
    const run = { step, previous, tick: clock.tick, hz: clock.simulationHz, fresh: draft.fresh, cancelled: true, ...pack([inputs, previous], { sends: true }) };
    pictures.flush();
    const thread = threadFor(step);
    Atomics.store(thread.flag, 0, 0);
    watch.awaited = thread.starved();
    post(thread, run, "export");
    setImmediate(() => {
      if (thread.run === run) release(thread, true);
    });
    let reply;
    while (!reply) {
      Atomics.wait(thread.flag, 0, 0);
      Atomics.store(thread.flag, 0, 0);
      do reply = thread.take(); while (reply && "report" in reply);
    }
    release(thread, reply.fatal);
    for (const [, text] of reply.warned ?? []) warned.push([step.id, text]);
    const { value, error, state } = result(run, reply);
    if (error) throw new Retold(error);
    draft.state = state;
    draft.timed = reply.timed;
    draft.due = reply.until?.due ?? undefined;
    return value;
  }

  async function settle(ms, done = () => !running()) {
    for (const end = clocks.wall() + ms; !done() && clocks.wall() < end;) await Bun.sleep(1);
    return done();
  }

  async function shutdown() {
    sync();
    const starved = [...threads.values(), ...ending].map(thread => thread.starved());
    for (let ms = GRACE; ms >= TRIFLE; ms = Math.max(0, ...starved.map(more => more())))
      if (await settle(ms, () => !threads.size && !ending.size)) return;
  }

  function serve(port, reply) {
    let run, last = false, news, timer, sent = -Infinity;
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
    function end(message) {
      run = undefined;
      clearTimeout(timer);
      timer = undefined;
      reply({ ...message, timed: clocks.leave() });
      if (last) leave();
    }
    function stray(error) {
      if (run) end({ error: trace(error), fatal: true });
      else console.error(error);
    }
    process.on("uncaughtException", stray);
    process.on("unhandledRejection", stray);
    process.prependListener("exit", code => {
      if (run) end({ error: "The code ended its own process with code " + code, fatal: true });
    });
    port.onmessage = async ({ data: task }) => {
      if (task === "abort") return run?.controller.abort();
      if (task === "end") {
        last = true;
        return run || leave();
      }
      const current = run = { controller: new AbortController() };
      let message, draft;
      try {
        pictures.patient(task.patience);
        watch.hear(task.heard);
        const { value: [inputs, previous], handles } = unpack(task);
        draft = {
          signal: run.controller.signal, state: previous?.state ?? null, again: task.again, fresh: task.again || task.fresh, film: task.patience === "export" ? { tick: task.tick, hz: task.hz } : null,
          report(value) {
            if (run !== current) return;
            news = value;
            const rest = sent + REPORTS - clocks.wall();
            if (rest <= 0) flush();
            else timer ??= setTimeout(flush, rest);
          },
        };
        clocks.enter(task.tick, task.hz);
        const returned = await perform(task, freezeTree(inputs), freezeTree(previous), draft);
        if (draft.film && draft.passing?.trouble) throw draft.passing.trouble;
        const { value, media } = pack([returned, draft.state, draft.fault ?? null], { known: handles, cuts: true });
        message = { value, media, passing: !!draft.passing };
      } catch (error) {
        message = { error: trace(error), passing: error?.passing };
      }
      pictures.rest();
      if (run === current) end({ ...message, told: draft?.told, until: draft && items.untilOf(draft), warned: warned.splice(0) });
    };
  }

  return { sync, advance, again, busy, report, wait, settle, shutdown, serve };
};
