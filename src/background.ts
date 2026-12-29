import type { Sent } from "./envoy.ts";
import type { Addresses, Clock, Distant, Doer, Draft, Errand, Fault, Given, Items, Media, Memory, Pictures, Plan, Reply, Results, Say, Show, Step, Steps, Thread, Owner, Values } from "./types.ts";

interface Task extends Sent, Pick<Draft, "required" | "ticking" | "scope">, Pick<Doer, "id" | "entry" | "call">, Pick<Errand, "clock" | "value" | "media" | "again"> { readonly read?: readonly string[]; readonly patience: Parameters<Pictures["patient"]>[0]; readonly heard: boolean; readonly closing?: boolean }
interface Look extends Pick<Reply, "value" | "media"> { readonly clock: Clock; readonly look: string; readonly turn?: number }
interface Surroundings extends Pick<Values, "emptyOutputs" | "kept" | "sameValue" | "trace" | "Reading">, Pick<Media, "pack" | "unpack" | "opening" | "pictures">, Pick<Given, "clocks" | "probe" | "Retold" | "troubleOf" | "spawn" | "watch"> {
  changed(id: string): void; plan(): Plan; readonly addresses: Addresses; readonly items: Items; again(id: string): void; requested(id: string): boolean; readonly freezeTree: Given["lists"]["freezeTree"];
  outputs(step: Pick<Doer, "def" | "outputs"> & { readonly spread?: Step["spread"] }, value: unknown): Results; perform(task: Task, inputs: Results, previous: Memory | null, draft: Draft): Results | Promise<Results>;
  readonly stopped: Steps["stopped"]; readonly tries: number; draw(step: Step, show: Show, given: Looked, clock: Clock, heard: () => void): unknown;
}
type Looked = readonly [inputs: Results, memory: Memory, whole?: readonly [given: Results, held: Results]];

export default (api: Surroundings) => {
  "use strict";
  const { addresses, clocks, probe, sameValue, kept, emptyOutputs, Reading, outputs, freezeTree, trace, troubleOf, Retold,
    pack, unpack, opening, perform, draw, stopped, tries, spawn, pictures, items, watch } = api;
  const THREADS = 8;
  const IDLE = 30_000;
  const GRACE = 100;
  const BUDGET = (watch.budget || 2_000) * (1 + tries);
  const deadlines = addresses.closing;
  const LINGER = 60_000;
  const REPORTS = 16;

  const closing = new Set<Thread>();
  const threads = new Map<string, Thread>();
  const ending = new Set<Thread>();
  const jobs = new Map<string, Errand>();
  let serial = 0, reported = false;

  function close(thread: Thread) {
    if (threads.get(thread.id) === thread) threads.delete(thread.id);
    disarm(thread);
    thread.run = thread.suspended = undefined;
    closing.delete(thread);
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
    const { look, step, all, draft, clock } = watch.node ?? {}, { answer, asking } = far, basis = look?.basis ?? [];
    const { known } = thread, open = threads.get(thread.id) === thread && known && step && draft;
    if (answer && (!open || answer.passing !== "late" && (!answer.timed || answer.tick === clock?.tick) && sameValue(answer.basis, basis))) {
      if (answer.error) throw new Retold(answer.error);
      if (answer.timed) clocks.note();
      return answer.value;
    }
    if (!open || !clock) return null;
    const { tick } = clock;
    if (!asking) {
      const [, inputs, outputs, state] = basis;
      const { handles, ...packed } = pack([show, inputs, { inputs, outputs, state }, step.spread.length ? all?.() : undefined], { known: known.handles, sends: true, numberOf });
      pictures.flush();
      far.asking = { basis, tick, handles, since: clocks.wall(), starved: thread.starved() };
      thread.asked.set(far.number, far);
      thread.port.postMessage({ look: far.number, turn: known.turn, clock, ...packed });
    } else if (watch.budget && !thread.run && clocks.wall() - asking.since >= BUDGET) {
      asking.since = Math.min(clocks.wall(), asking.since + asking.starved());
      if (clocks.wall() - asking.since >= BUDGET) {
        close(thread);
        far.answer = { basis, tick, error: stopped(step, `function ${look?.name}`, BUDGET) };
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
    api.changed(thread.id);
    reported = true;
  }

  function open(run: Errand<Doer>, reply: Reply) {
    const work = reply.error || run.cancelled ? null : opening(reply, run.handles, run.thread?.joined, distantIn(run.thread as Thread));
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
    thread.joined = opened?.joined;
    if (opened) thread.known = holding(opened.handles) ? { turn, handles: opened.handles } : undefined;
  }

  function launch({ id, def }: Doer) {
    const thread: Thread = { id, asked: new Map(), request: def.request, ...(spawn as Exclude<typeof spawn, false | undefined>)([def.request], () => {
      ending.delete(thread);
      if (threads.get(id) !== thread) return;
      const { run } = thread;
      threads.delete(id);
      closing.delete(thread);
      disarm(thread);
      hears(run, (run?.step as Step | undefined)?.media?.reads.names);
      conclude(run, { error: "The code ended its own thread" });
    }) };
    thread.port.onmessage = ({ data }: { readonly data: Reply }) => {
      if (data.connect) return thread.connect?.(data);
      const { run } = thread;
      if (data.waits !== undefined) return watch.waits?.(data.waits);
      if (data.asks) {
        if (run && !run.closing && !run.cancelled && ordered(run) && addresses.waitsFor(data.asks)) return (run.asks ??= []).push(data);
        addresses.hear(thread, run, data);
        return;
      }
      if (threads.get(id) === thread && data.look !== undefined) return answered(thread, data);
      if (threads.get(id) !== thread || !run) return;
      if (data.late !== undefined) {
        if (!run.cancelled) { run.late = data.late; api.changed(id); }
        watch.ready?.();
        return;
      }
      if (data.owner) {
        const { key, file, names, files } = data.owner;
        if (run.item?.key !== key) {
          if (run.item?.expired || run.item?.stopped && !run.closing && !run.cancelled) disarm(thread);
          run.item = { key, files, writes: file ? { file } : undefined };
          if (run.cancelled) guard(thread, run);
        }
        if (names) {
          (run.item.read ??= new Reading(run.read?.names ?? [])).take(names);
          check(run);
        }
        return;
      }
      if (data.draining !== undefined) {
        if (!data.draining && run.item) thread.files?.delete(run.item.key);
        if (!run.closing && !run.cancelled) {
          if (!data.draining) disarm(thread);
          else if (!run.item?.stopped) guard(thread, run);
        }
        return;
      }
      if (data.read !== undefined) { hears(run, [data.read]); return check(run); }
      if ("report" in data) {
        run.report = unpack(data, run.handles).value as Results;
        if (!run.cancelled) api.changed(id);
        reported ||= !run.cancelled;
        return;
      }
      if (probe.on && run.posted !== undefined && !run.cancelled && !run.closing) probe.background(id, run.posted);
      if (data.cleanup && run.film && !run.closing && !run.cancelled) {
        if (data.error) data.error = [data.error, ...data.cleanup].join("\n");
        else data.fault = [data.fault, ...data.cleanup].filter(Boolean).join("\n");
      }
      if (run.closing || run.cancelled) {
        for (const text of [data.error, ...data.cleanup ?? []]) if (text) {
          if (run.film) failures.push([thread.id, text]);
          else if (!run.cancelled || text !== data.error) console.error(thread.id + ": " + text);
        }
      }
      if (run.closing) {
        close(thread);
        conclude(run, data);
        return;
      }
      if (thread.files?.size) {
        const open = new Set(data.open);
        for (const key of thread.files.keys()) if (!open.has(key)) thread.files.delete(key);
      }
      thread.suspended = data.open?.length ? run : undefined;
      if (thread.suspended && run.cancelled) return finish(thread, true);
      closing.delete(thread);
      release(thread, data.fatal || !!run.cancelled && !thread.native());
      open(run, data);
    };
    threads.set(id, thread);
    return thread;
  }

  function hears(run: Errand<Doer> | undefined, names: Iterable<string> = []) {
    for (const name of names) if (name) run?.read?.note(name);
      else if (run && "media" in run.step) (run.step as Step).media.remembers = true;
  }

  function release(thread: Thread, broken?: boolean) {
    disarm(thread);
    const resident = thread.run?.step.def.background;
    thread.run = undefined;
    if (broken) return close(thread);
    for (const { asking } of thread.asked.values()) if (asking) asking.since = clocks.wall();
    if (!thread.suspended && !resident) thread.timer = setTimeout(() => thread.known || close(thread), IDLE);
  }

  function threadFor({ step, draft }: Errand) {
    const thread = threads.get(step.id);
    if (thread?.run || !thread?.suspended && threads.values().filter(({ id, run, suspended }) => run && run.draft.scope === draft.scope && !suspended && !run.closing && !addresses.waits(id)).toArray().length >= THREADS) return;
    if (thread?.request === step.def.request) return thread;
    if (thread) {
      finish(thread, true);
      if (thread.run) return;
    }
    return launch(step);
  }

  function post(thread: Thread, run: Errand) {
    const { step, clock, value, media } = run;
    thread.port.postMessage({ id: step.id, entry: step.entry, call: step.call, required: run.draft.required, ticking: run.draft.ticking, scope: run.draft.scope, clock, value, media, patience: run.film ? "export" : "still", heard: !!watch.waits, again: run.again, read: step.entry && (step as Step).media.reads.read, number: run.number, mode: run.mode, stamps: addresses.radio.within(run.draft.scope, () => addresses.stampsOf(step.id)) } satisfies Task);
    disarm(thread);
    thread.run = run;
    if (run.draft.plan) run.document = api.plan();
    run.seen = run.posted = clocks.wall();
    run.thread = thread;
  }

  function ordered(run: Errand) {
    return jobs.values().find(other => other.draft.scope === run.draft.scope && !other.reply && !other.cancelled) !== run;
  }

  function pump() {
    for (const run of jobs.values()) {
      if (run.cancelled || run.reply) continue;
      if (!run.thread) {
        const thread = threadFor(run);
        if (!thread) continue;
        post(thread, run);
      }
      if (run.asks && !ordered(run)) for (const data of run.asks.splice(0)) addresses.hear(run.thread!, run, data);
    }
  }

  function conclude(run: Errand | undefined, reply: Reply) {
    if (run) { run.reply = reply; api.changed(run.step.id); }
    pump();
    if (run?.draft.plan && !jobs.values().some(job => job.draft.scope === run.draft.scope && !job.reply)) watch.ready?.();
  }

  function cancel(run: Errand<Doer>) {
    const { thread } = run;
    run.cancelled = true;
    if (thread?.run !== run) return;
    closing.add(thread);
    for (const data of run.asks ?? []) addresses.hear(thread, run, data);
    thread.tell("abort");
    guard(thread, run);
  }

  function disarm(thread: Thread) {
    clearTimeout(thread.timer);
    deadlines.done(thread);
  }

  function guard(thread: Thread, run: Errand) {
    const file = run.item?.writes?.file;
    deadlines.start(thread, file ?? [...thread.files?.values().flatMap(names => names.values()) ?? []].join(", "));
    clearTimeout(thread.timer);
    thread.timer = setTimeout(function stop() {
      if (thread.run !== run) return;
      addresses.gather();
      if (!deadlines.expired(thread)) { thread.timer = setTimeout(stop, GRACE); return; }
      const writes = run.item?.writes;
      const { item } = run;
      const stalled = (files: Iterable<string>) => {
        const list = [...files].join(", ");
        const error = `Gemma stopped ${thread.id} after ten seconds without a write${list ? " to " + list : ""}.`;
        console.error(error);
        return error;
      };
      if (item) {
        item.expired = true;
        const error = stalled(thread.files?.get(item.key) ?? (writes ? [writes.file] : []));
        thread.files?.delete(item.key);
        if (run.film) failures.push([thread.id, error]);
        thread.tell({ expire: item.key });
      }
      thread.timer = setTimeout(() => {
        if (thread.run !== run || run.item !== item) return;
        const unclosed = new Set(thread.files?.values().flatMap(files => files.values()));
        const error = !item || unclosed.size ? stalled(unclosed) : undefined;
        if (error && run.film) failures.push([thread.id, error]);
        release(thread, true);
        conclude(run, { error, skipped: true });
      }, item ? GRACE * 5 : 0);
    }, GRACE);
  }

  function invalidate(run: Errand) {
    if (!run.item || run.item.stopped || run.thread?.run !== run) return;
    run.item.stopped = true;
    run.thread.tell({ cancel: run.item.key });
    guard(run.thread, run);
  }

  function check(run: Errand) {
    const { document: plan, step } = run, read = run.item?.read;
    if (!plan || !read || run.closing || run.cancelled) return;
    const next = api.plan(), current = next.get(step.id), was = plan.get(step.id);
    if (!current || !was || plan === next) return;
    const seen = new Set<string>();
    function changed(id: string): boolean {
      if (seen.has(id)) return false;
      seen.add(id);
      const prior = plan!.get(id), now = next.get(id);
      return !prior || !now || prior.signature !== now.signature || prior.wires.some(([, from]) => changed(from.node));
    }
    if (read.fits(was.values, current.values) && !was.bindings.some(([name, from], i) => !read.idle(was.asked[name]) &&
      (!sameValue(from, current.bindings[i]?.[1]) || from && changed(from.node)))) return;
    if (!run.reply) invalidate(run);
    else if (run.thread?.suspended === run && !run.thread.run && !was.spread.length) finish(run.thread, true);
  }

  const failures: [string, string][] = [];
  function finish(thread: Thread, stop: boolean) {
    const prior = thread.suspended;
    if (!prior) return close(thread);
    const run: Errand = { ...prior, closing: true, cancelled: false, reply: undefined, item: undefined, number: ++serial };
    const { id } = thread, { number, mode, clock, film } = run;
    closing.add(thread);
    thread.run = run;
    thread.suspended = undefined;
    thread.port.postMessage({ id, number, mode, clock, closing: true, heard: false, patience: film ? "export" : "still", stamps: [] } satisfies Task);
    if (stop) cancel(run);
  }

  function sync(plan?: Plan, stop = true) {
    for (const run of jobs.values()) {
      const step = plan?.get(run.step.id);
      if (!step || step.entry.owner !== run.step.entry?.owner || step.def.request !== run.step.def.request || !sameValue(step.outputs, run.step.outputs)) {
        if (!run.cancelled) cancel(run);
        jobs.delete(run.step.id);
        api.changed(run.step.id);
      } else check(run);
    }
    for (const thread of threads.values()) if (!thread.run) {
      const step = plan?.get(thread.id), run = thread.suspended;
      if (step?.def.request !== thread.request || run && (step.entry.owner !== run.step.entry?.owner || !sameValue(step.outputs, run.step.outputs))) finish(thread, stop);
      else if (run) check(run);
    }
    pump();
  }

  function blocked() {
    return jobs.values().find(run => !run.reply && !run.cancelled && run.late !== undefined);
  }

  function resume() {
    for (const run of jobs.values()) if (run.late !== undefined && !run.reply && !run.cancelled) {
      run.late = undefined;
      api.changed(run.step.id);
      run.thread!.port.postMessage("retry");
    }
  }

  function running(scope?: string) {
    for (const [id, run] of jobs) if (!run.cancelled && !run.reply && run.item?.read && addresses.radio.within(run.draft.scope, () => addresses.moved(id, run.seen, run.item?.files, run.item))) invalidate(run);
    const here = (run?: Errand) => scope === undefined || run?.draft.scope === scope;
    return closing.values().some(thread => scope === undefined || api.plan().get(thread.id)?.entry.owner === scope) || jobs.values().some(run => here(run) && !run.reply && (!run.cancelled || run.thread?.run === run));
  }

  function wait(step: Doer, inputs: Results | null, clock: Clock, draft: Draft, previous?: Memory | null) {
    const { id } = step, { media } = step as Step;
    const run: Errand = {
      step, inputs: inputs ?? {}, clock, mode: addresses.mode(), draft, film: !!draft.film || !!step.call, start: addresses.radio.start(), number: ++serial, reads: new Map(), seen: clocks.wall(),
      read: media && new Reading(media.reads.names), again: api.requested(id), ...pack([inputs, !!previous], { sends: true, numberOf }),
    };
    addresses.begun(id);
    jobs.set(id, run);
    api.changed(id);
    pictures.flush();
    pump();
    return () => {
      if (jobs.get(id) === run) { jobs.delete(id); api.changed(id); }
      addresses.over(id, run.number);
      if (run.cancelled) return;
      const reply = run.reply!;
      if (media) {
        media.remembers ||= !!reply.remembers;
        media.reads.take(run.read!.read);
      }
      draft.effects = { files: new Map([...run.reads, ...reply.until?.files ?? []]), paths: reply.until?.paths && new Set(reply.until.paths) };
      draft.reported = run.report;
      draft.offered = reply.offered;
      draft.timed = Math.max(draft.timed ?? 0, reply.time ?? 0);
      if (reply.skipped) return;
      if (reply.passing === "late") throw { message: reply.error ?? "", passing: "late" } satisfies Fault;
      if (reply.readFault && draft.film) watch.blame?.(new Retold(reply.readFault.message, reply.readFault.by), false);
      draft.place = reply.place;
      if (reply.error) throw new Retold(reply.error);
      const [returned, state] = (reply.opened ?? unpack(reply, run.handles)).value as readonly [unknown, unknown];
      Object.assign(draft, { state: freezeTree(state), error: reply.sentence ?? reply.cleanup?.[0], fault: reply.fault });
      return outputs(step, returned);
    };
  }

  async function settle(ms: number, done = () => !running() || !!blocked()) {
    for (const end = clocks.wall() + ms; !done() && clocks.wall() < end; addresses.gather()) await Bun.sleep(1);
    return done();
  }

  async function complete(stop = false) {
    addresses.finishing();
    sync(undefined, stop);
    addresses.gather();
    await settle(Infinity, () => {
      if (stop || watch.ending?.()) {
        stop = true;
        for (const thread of threads.values()) if (thread.run && !thread.run.cancelled) cancel(thread.run);
      }
      watch.beat();
      return !running();
    });
    await addresses.settled();
    if (stop) {
      for (const thread of threads.values()) close(thread);
      await settle(GRACE, () => !ending.size);
    }
    return failures.splice(0);
  }

  const shutdown = () => complete(true);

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
    function face({ look, turn: asked, clock, ...parcel }: Look) {
      let timed = false, message: Reply = { passing: "late" };
      if (!run) pictures.patient("still");
      try {
        if (step && asked === turn) {
          const { value: given, handles } = unpack(parcel, held as readonly object[]), [show, ...rest] = given as readonly [Show, ...Looked];
          const { value, media } = pack(draw(step, show, rest, clock, () => { timed = true; }), { known: handles, cuts: true });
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
      const time = clocks.leave();
      reply({ ...message, time: Math.max(time, message.time ?? 0) });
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
    let retry: (() => void) | undefined;
    port.onmessage = async ({ data: task }: { readonly data: Task | Look | { readonly cancel: number } | { readonly expire: number } | "abort" | "end" | "retry" }) => {
      if (task === "abort") run?.controller.abort();
      if (task === "abort" || task === "retry") return retry?.();
      if (task === "end") {
        last = true;
        return run || leave();
      }
      if ("expire" in task) {
        const turn = watch.node?.draft?.turn;
        if (turn?.key === task.expire) turn.expire?.();
        return;
      }
      if ("cancel" in task) {
        const turn = watch.node?.draft?.turn;
        if (turn?.key === task.cancel) {
          turn.controller.abort();
          retry?.();
        }
        return;
      }
      if (hears?.(task)) return;
      if ("look" in task) return face(task);
      const current = run = { controller: new AbortController() };
      let message: Reply, draft: Draft | undefined;
      try {
        pictures.patient(task.patience);
        watch.run = { kept: watch.run?.kept };
        watch.hear(task.heard);
        const { value: given, handles } = task.closing ? { value: [{}, null], handles: [] } : unpack(task, undefined, undefined, heldAt), [inputs, prior] = given as readonly [Results, Memory | boolean | null];
        const previous = typeof prior === "boolean" ? prior ? memory : null : prior;
        const received = kept({ ...freezeTree(inputs) }, previous?.inputs);
        draft = {
          step: task.closing ? step : undefined, required: task.required, ticking: task.ticking, scope: task.scope, signal: run.controller.signal, state: previous?.state ?? null, again: task.again, fresh: task.again, film: task.patience === "export" ? task.clock : null,
          heard: read => reply({ read }),
          draining: draining => reply({ draining }),
          using({ key, names, files, file, whole, heeds, draft }: Owner) {
            reply({ owner: { key, names: heeds ? whole ? draft.runner?.media.reads.names : [...names] : undefined, files, file } });
          },
          waitLate: task.mode === "exact" && task.patience !== "export" && !task.closing ? async late => {
            const { signal } = current.controller;
            signal.throwIfAborted();
            await new Promise<void>(resolve => {
              retry = resolve;
              reply({ late });
            });
            retry = undefined;
            signal.throwIfAborted();
          } : undefined,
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
        watch.moment = task.clock;
        clocks.enter(task.clock);
        const returned = Object.freeze(kept(await perform(task, received, previous, draft), previous?.outputs));
        step = draft.step ?? step;
        const local = step?.def.background;
        const face = !step?.def.background || step.def.display;
        const { value, media, handles: all } = pack([returned, face ? draft.state : null], { known: handles, cuts: true, numberOf: numbered });
        if (local && !draft.skipped && !task.closing && task.ticking !== false && !current.controller.signal.aborted) memory = { inputs: received, outputs: returned, state: draft.state };
        held = holding(all) ? all : [];
        message = { value, media, turn: ++turn, passing: !!draft.effects?.passing, fault: draft.fault, place: draft.place, sentence: draft.error, remembers: draft.runner?.media.remembers };
      } catch (error) {
        message = error instanceof Retold && error.failed && error.by !== draft?.step?.id && draft?.step
          ? { value: [emptyOutputs(draft.step.outputs), null] }
          : { error: trace(error), passing: troubleOf(error).passing, place: troubleOf(error).place };
      }
      step = draft?.step ?? step;
      pictures.rest();
      const { readFault, proofs = new Set<object>(), kept: retained = new Set<object>() } = watch.run ?? {};
      watch.run = { kept: message.passing === "late" ? retained.union(proofs) : proofs };
      if (run === current) end({ ...message, readFault, open: draft?.open, offered: draft?.offered, skipped: draft?.skipped, cleanup: draft?.cleanup, time: draft?.timed, until: draft && items.untilOf(draft.effects) });
    };
  }

  return {
    sync, again: api.again, wait, running, blocked, resume, settle, shutdown, complete, serve,
    failure: () => jobs.values().find(run => run.draft.required && !run.cancelled && (run.reply?.error || run.reply?.fault)),
    job: (id: string) => jobs.get(id),
    reported() { const sent = reported; reported = false; return sent; },
  };
};
