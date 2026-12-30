import type { Addresses, Clock, Draft, Errand, Given, Memory, Plan, Results, Step, Steps, Values } from "./types.ts";

interface Surroundings extends Pick<Values, "sameValue" | "trace" | "Reading">, Pick<Given, "clocks" | "watch"> {
  changed(id: string): void; plan(): Plan; readonly addresses: Addresses; again(id: string): void; requested(id: string): boolean;
  readonly enter: Steps["enter"]; readonly leave: Steps["leave"]; readonly endTurn: Steps["endTurn"];
}

export default (api: Surroundings) => {
  "use strict";
  const { addresses, clocks, sameValue, Reading, trace, watch } = api;
  const GRACE = 100, deadlines = addresses.closing;
  const jobs = new Map<string, Errand>();
  const suspended = new Map<string, { step: Step; run: Errand }>();
  const retiring = new Set<Promise<void>>();
  let serial = 0, reported = false;

  function conclude(run: Errand, reply: NonNullable<Errand["reply"]>) {
    run.reply = reply;
    run.document = undefined;
    if (!run.cancelled) api.changed(run.step.id);
    if (run.draft.plan && !jobs.values().some(job => job.draft.scope === run.draft.scope && !job.reply)) watch.ready?.();
    run.draft.plan = undefined;
  }

  function cancel(run: Errand) {
    run.cancelled = true;
    if (run.work && !run.reply) retiring.add(run.work);
    run.controller.abort();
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
    if (!run.reply) run.controller.abort();
  }

  function deadline(run: Errand) {
    deadlines.start(run, run.item?.writes?.file ?? "");
    const timer = setInterval(() => {
      if (!deadlines.expired(run)) return;
      clearInterval(timer);
      if (run.item) run.item.expired = true;
      run.draft.turn?.expire?.();
    }, GRACE);
    return () => {
      clearInterval(timer);
      deadlines.done(run);
    };
  }

  const failures: [string, string][] = [];
  function sync(plan?: Plan) {
    for (const [id, { step, run }] of suspended) {
      const next = plan?.get(id);
      if (next && next.def.local === step.def.local && sameValue(next.outputs, step.outputs)) continue;
      suspended.delete(id);
      const { clock } = run;
      const done = clocks.isolate(watch, clock, async () => {
        const draft: Draft = { runner: step.runner };
        const done = deadline(run);
        run.controller.abort();
        api.enter(step, undefined, { clock, draft });
        try {
          await api.endTurn(draft);
          for (const text of draft.cleanup ?? []) {
            if (run.film) failures.push([id, text]);
            else console.error(id + ": " + text);
          }
        } finally {
          done();
          clocks.leave();
          api.leave(null);
        }
      });
      retiring.add(done);
      void done.then(() => retiring.delete(done), error => {
        retiring.delete(done);
        console.error(id + ": " + trace(error));
      });
    }
    for (const run of jobs.values()) {
      const step = plan?.get(run.step.id);
      if (!step || step.entry.owner !== run.step.entry?.owner || step.def.request !== run.step.def.request || step.def.local !== run.step.def.local || !sameValue(step.outputs, run.step.outputs)) {
        if (!run.cancelled) cancel(run);
        jobs.delete(run.step.id);
        api.changed(run.step.id);
      } else check(run);
    }
  }

  function running(scope?: string) {
    for (const [id, run] of jobs) if (!run.cancelled && !run.reply && run.item?.read && addresses.radio.within(run.draft.scope, () => addresses.moved(id, run.seen, run.item?.files, run.item))) run.controller.abort();
    return jobs.values().some(run => (scope === undefined || run.draft.scope === scope) && !run.reply && !run.cancelled);
  }

  function inPlace(run: Errand, step: Step, previous: Memory | null) {
    const { clock, draft, inputs } = run, { id, media } = step;
    suspended.delete(id);
    const { controller } = run;
    const local = step.def.local!;
    local.running = true;
    run.document = api.plan();
    draft.signal = controller.signal;
    draft.errand = run;
    draft.accept = () => addresses.radio.within(draft.scope, () => addresses.radio.accept(run));
    let done: (() => void) | undefined;
    const cancelled = () => { done = deadline(run); };
    controller.signal.addEventListener("abort", cancelled, { once: true });
    draft.again = run.again;
    draft.report = value => {
      run.report = value;
      reported ||= !run.cancelled;
    };
    draft.using = turn => {
      if (run.item?.key !== turn.key) run.item = { key: turn.key, files: turn.files };
      if (turn.heeds) {
        run.item.read = new Reading(media.reads.names);
        run.item.read.take(turn.names);
        check(run);
      }
    };
    let result: Results | undefined, fault: { error: unknown } | undefined;
    const prior = run.mode !== "live" && jobs.values().filter(other => other !== run && other.draft.scope === draft.scope && !other.cancelled && !other.reply).toArray().at(-1)?.work;
    const work = clocks.isolate(watch, clock, async () => {
      if (prior) await prior;
      if (run.cancelled) return;
      api.enter(step, Object.values(inputs), { clock, draft });
      media.reads.begin();
      try {
        result = await step.run(inputs, previous, draft);
      } catch (error) {
        fault = { error };
      } finally {
        if (controller.signal.aborted) await api.endTurn(draft);
        if (draft.turn?.iterator && !run.cancelled) suspended.set(id, { step, run });
        run.read!.take(media.reads.read);
        draft.timed = Math.max(draft.timed ?? 0, clocks.leave());
        api.leave(null);
        if (step.def.local) step.def.local.revision++;
      }
    });
    run.work = work.then(() => conclude(run, fault ? { error: trace(fault.error) } : {}), error => {
      fault = { error };
      conclude(run, { error: trace(error) });
    }).finally(() => {
      local.running = false;
      local.install?.();
      local.install = undefined;
      controller.signal.removeEventListener("abort", cancelled);
      done?.();
      retiring.delete(run.work!);
    });
    return () => {
      if (jobs.get(id) === run) jobs.delete(id);
      addresses.over(id, run.number);
      if (run.cancelled || draft.skipped) return;
      draft.reported = run.report;
      media.reads.take(run.read!.read);
      if (fault) throw fault.error;
      return result;
    };
  }

  function wait(step: Step, inputs: Results, clock: Clock, draft: Draft, previous?: Memory | null) {
    const { id, media } = step;
    const run: Errand = {
      step, inputs, clock, mode: addresses.mode(), draft, film: !!draft.film, start: addresses.radio.start(), number: ++serial, seen: clocks.wall(),
      read: new Reading(media.reads.names), again: api.requested(id), controller: new AbortController(),
    };
    addresses.begun(id);
    jobs.set(id, run);
    api.changed(id);
    return inPlace(run, step, previous ?? null);
  }

  async function settle(ms: number, done = () => !running()) {
    for (const end = clocks.wall() + ms; !done() && clocks.wall() < end; addresses.gather()) await Bun.sleep(1);
    return done();
  }

  async function complete() {
    addresses.finishing();
    sync();
    addresses.gather();
    await settle(Infinity, () => {
      watch.beat();
      return !running() && !retiring.size;
    });
    await addresses.settled();
    return failures.splice(0);
  }

  return {
    sync, again: api.again, wait, running, settle, complete,
    failure: () => jobs.values().find(run => run.draft.required && !run.cancelled && (run.reply?.error || run.reply?.fault)),
    job: (id: string) => jobs.get(id),
    reported() { const sent = reported; reported = false; return sent; },
  };
};
