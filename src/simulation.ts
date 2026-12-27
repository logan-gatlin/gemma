import type { Clock, Given, Io, Mode, Pictures, Plan, Results, Sample, Samples, Source, Step, Steps, Values } from "./types.ts";

export interface Options {
  readonly requested?: readonly string[]; readonly strict?: boolean; readonly limit?: number; readonly skip?: boolean; readonly leap?: boolean; readonly hold?: boolean; readonly awake?: boolean; readonly before?: boolean; readonly mode?: Mode;
  incoming?(samples: Samples): readonly string[]; committed?(samples: Samples, time: number): unknown;
}
export interface Progress {
  readonly reached: boolean; readonly held: string | null; readonly tick: number | null; readonly time: number; next: number | null; readonly steps: number;
  listening?: boolean; io_changed?: boolean; running?: number; look?: number;
}
interface Surroundings extends Pick<Pictures, "failedIn">, Pick<Steps, "evaluate" | "carry" | "stuckAt" | "resolveValues" | "each" | "items">, Pick<Values, "sameValue" | "emptyOutputs" | "portioned">, Pick<Io, "holds" | "awake">, Pick<Given, "troubleOf" | "Retold" | "watch"> {
  begin(clock: Clock, ...seen: readonly (Samples | undefined)[]): void; repeats(): boolean; settled(): void; outdated(id: string): boolean; tidy(sim: object, state: object, waits: boolean): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { failedIn, evaluate, carry, stuckAt, resolveValues, sameValue, emptyOutputs, portioned, items, each, holds, awake, begin, repeats, settled, outdated, tidy, troubleOf, Retold, watch } = api;

  function tickAt(time: number, hz: number) {
    const nearest = Math.round(time * hz);
    if (!Number.isSafeInteger(nearest) || !Number.isFinite(time) || time < 0)
      throw RangeError("Invalid simulation time");
    const aligned = Math.round(time * 1e9) === Math.round(nearest / hz * 1e9);
    return aligned ? nearest : Math.floor(time * hz);
  }

  type Past = ReadonlyMap<string, Results | undefined>;
  interface State {
    tick: number; readonly samples: Samples; late: Past; next: Past; edited?: boolean; observed?: Samples; previews?: Samples; held?: { index: number; message: string };
  }

  function initialState(): State {
    return { tick: -1, samples: new Map(), late: new Map(), next: new Map() };
  }

  function valueOf({ node, port, late }: Source, samples: Samples, past: Past) {
    return (late ? past.get(node) : samples.get(node)?.value)?.[port] ?? null;
  }

  function read(step: Step, samples: Samples, past: Past) {
    return step.wires.map(wire => valueOf(wire[1], samples, past));
  }

  const beside = ({ def }: Step, compiled = false) => !!def.connect && !def.answers || def.background && !compiled;
  const keeps = ({ media }: Step) => media.remembers !== false || !!media.stores;

  function changed(step: Step, samples: Samples, past: Past, tick: number, old: Sample | undefined, compiled: boolean) {
    const raw = old?.raw, { reads } = step.media, alone = beside(step, compiled), all = alone || old?.refused || !!old?.timeout;
    if (!raw || old.late || step.timeout !== old.timeout || old.passing && old.passing.until <= tick || old.due !== undefined && old.due <= tick) return true;
    if (old.timed && old.tick !== tick || watch.acts && outdated(step.id)) return true;
    for (let i = 0; i < raw.length; i++) {
      const [name, from] = step.wires[i], now = valueOf(from, samples, past);
      if (now !== raw[i] && (all || step.parts.has(name) || !reads.idle(step.asks[i])) && !sameValue(now, raw[i])) return true;
    }
    return false;
  }

  function seen(step: Step, samples: Samples, past: Past, old: Sample): Sample {
    if (old.delayed !== undefined && old.delayed !== watch.moment?.tick) old = { ...old, error: undefined, delayed: undefined };
    if (!step.media.reads.partial) return old;
    const raw = read(step, samples, past);
    return raw.every((value, i) => sameValue(value, (old.now ?? old.raw)?.[i])) ? old : { ...old, now: raw, inputs: resolveValues(step, raw, old) };
  }

  const refreshed = (step: Step, sample: Sample): Sample => sample.raw && sample.inputs ? { ...sample, inputs: resolveValues(step, sample.now ?? sample.raw, sample) } : sample;

  function blame(samples: Samples, error: unknown) {
    if (!(error instanceof Retold && error.by)) return false;
    const maker = samples.get(error.by);
    if (!maker) return false;
    const failed = failedIn(maker.value, error.by);
    samples.set(error.by, { ...maker, error: failed?.message ?? error.message, delayed: failed ? undefined : watch.moment?.tick });
    return true;
  }

  function checked<T>(values: readonly T[], visit: (value: T) => void, live?: Samples) {
    let fault: Error | undefined;
    watch.blame = (error, preparing) => {
      if (!error.by) return;
      if (!live && !preparing) fault ??= new Retold(error.by + ": " + error.message);
      if (live && error.failed) blame(live, error);
    };
    try {
      return each(values, value => {
        visit(value);
        if (fault) throw fault;
      });
    } catch (error) {
      throw fault ?? error;
    } finally {
      watch.blame = undefined;
    }
  }

  function run(steps: readonly Step[], samples: Samples, strict: boolean, visit: (step: Step) => void) {
    const live = strict ? undefined : samples;
    if (checked(steps, visit, live)) checked(steps.filter(({ id, timeout }) => timeout && timeout !== samples.get(id)?.timeout), visit, live);
  }

  function attempt(step: Step, samples: Samples, past: Past, old: Sample | undefined, exact: boolean, visit: () => void) {
    try {
      visit();
    } catch (error) {
      if (error instanceof Retold && error.by) {
        samples.set(step.id, { ...old, error: undefined, value: emptyOutputs(step.outputs), raw: read(step, samples, past) });
        return;
      }
      const { passing, message } = troubleOf(error);
      if (passing !== "late") throw error;
      if (exact) throw stuckAt(step, message);
      samples.set(step.id, { ...old ?? { inputs: step.fixed, value: emptyOutputs(step.outputs), previous: null }, late: true });
      return message ?? "";
    }
  }

  function runTick(steps: readonly Step[], state: State, from: Samples, clock: Clock, strict: boolean, hold: boolean, exact: boolean, compiled: boolean) {
    const { samples, late, edited, observed: previews = state.previews, held } = state;
    begin(clock, samples, previews);
    state.held = undefined;
    const still = (step: Step, sample?: Sample) => sample && !changed(step, samples, late, clock.tick, sample, compiled) ? seen(step, samples, late, sample) : undefined;
    const how = { edited, ticking: true };
    const visit = (step: Step) => {
      const { id } = step, old = samples.get(id), ahead = previews && !beside(step) && !step.def.connect && (!keeps(step) || old === from.get(id)) ? previews.get(id) : undefined;
      samples.set(id, still(step, old) ?? still(step, ahead) ?? evaluate(step, read(step, samples, late), old, clock, strict, how));
    };
    run(steps, samples, strict, step => {
      if (state.held || (step.index ?? 0) < (held?.index ?? 0)) return;
      const reason = attempt(step, samples, late, samples.get(step.id), exact, () => visit(step));
      if (hold && reason !== undefined) state.held = { index: step.index ?? 0, message: stuckAt(step, reason).message };
    });
  }

  const deepOf = ({ spread }: Step, name: string) => spread.filter(ports => ports.includes(name)).length;

  return class Simulation {
    static tickAt = tickAt;
    static checked = checked;
    hz: number;
    plan: Plan;
    began?: number;
    readonly compiled: boolean;
    busy?: string | null;
    state: State;
    readonly steps: readonly Step[];
    readonly loops: readonly string[];
    readonly speakers: readonly Step[];
    readonly drivers: readonly Step[];
    readonly sounds: boolean;
    readonly heard: ReadonlySet<string>;

    constructor(plan: Plan, hz: number, prior?: Simulation, compiled = false) {
      this.hz = hz;
      this.plan = plan;
      this.compiled = compiled;
      this.steps = [...plan.values()];
      this.loops = this.steps.filter(({ held }) => held.length).map(({ id }) => id);
      this.speakers = plan.values().filter(step => step.def.speaker).toArray();
      this.drivers = plan.values().filter(step => step.def.drives).toArray();
      const ears = compiled ? plan.values().filter(step => JSON.stringify(step.shapes).includes('"sound"')).toArray() : [];
      this.sounds = this.speakers.length + ears.length > 0;
      this.heard = new Set([...this.speakers, ...this.drivers, ...ears].map(({ id }) => id));
      this.state = initialState();
      if (prior) this.reuse(prior);
    }

    blame(error: unknown) {
      const { samples, observed } = this.state;
      if (observed && observed !== samples) blame(observed, error);
      return blame(samples, error);
    }

    reuse(prior: Simulation) {
      const state = this.state, shown = prior.state.observed ?? prior.state.previews ?? prior.state.samples;
      state.tick = prior.state.tick;
      state.edited = true;
      const previews: Samples = state.previews = new Map();
      for (const step of this.steps) {
        const old = prior.plan.get(step.id), cache = prior.state.samples.get(step.id), preview = shown.get(step.id);
        if (!old) continue;
        if (old.signature === step.signature) {
          const kept = (sample: Sample) => old === step ? sample : refreshed(step, sample);
          if (preview) previews.set(step.id, kept(preview));
          if (cache) state.samples.set(step.id, kept(cache));
          continue;
        }
        const empty: Sample = { value: emptyOutputs(step.outputs), previous: null };
        const ports = Object.keys(step.outputs), both = ports.filter(name => old.outputs[name]);
        const goesOn = old.def.execute === step.def.execute && sameValue(old.spread, step.spread) && (both.length || !ports.length) &&
          both.every(name => sameValue(old.outputs[name], step.outputs[name]));
        const carried = (sample: Sample): Sample => ({
          ...sample, value: portioned(step.outputs, sample.value), previous: sample.previous && { ...sample.previous, outputs: portioned(step.outputs, sample.previous.outputs) }, raw: undefined, came: undefined, error: step.def.background ? sample.error : undefined,
        });
        if (preview?.inputs && old.def.execute === step.def.execute) {
          const inputs = Object.fromEntries(Object.entries(preview.inputs).map(([name, value]) =>
            [name, sameValue(old.shapes[name], step.shapes[name]) && deepOf(old, name) === deepOf(step, name) ? value : null]));
          previews.set(step.id, { ...goesOn ? carried(preview) : empty, inputs });
        }
        if (cache && (step.def.connect ? holds(step) : goesOn)) state.samples.set(step.id, carried(cache));
      }
      state.late = this.heldIn(state.samples, prior.state.late);
      state.next = this.heldIn(state.samples, prior.state.next);
    }

    heldIn(samples: Samples, past?: Past): Past {
      return new Map(this.loops.map(id => [id, past?.has(id) && samples.has(id) ? past.get(id) : samples.get(id)?.value]));
    }

    demand(requested?: readonly string[]): readonly Step[] {
      if (!requested) return this.steps;
      const needed = new Set([...requested, ...this.loops]), steps: Step[] = [];
      for (const step of this.steps.toReversed()) {
        if (!(keeps(step) || beside(step, this.compiled) || step.sink || needed.has(step.id))) continue;
        steps.push(step);
        for (const [, from] of step.wires) needed.add(from.node);
      }
      return steps.reverse();
    }

    stays(step: Step, committed?: Sample) { return beside(step, this.compiled) || step.media.remembers !== false && (!step.calm || committed?.timed === 2); }

    owes(steps: readonly Step[]) {
      const { samples, observed = samples } = this.state;
      return steps.filter(step => observed.get(step.id)?.late && !this.stays(step, samples.get(step.id))).length;
    }

    observe(state: State, strict: boolean, steps: readonly Step[], hold = false, exact = false): string | null {
      const samples = new Map(state.samples), { late } = state;
      const clock = { tick: Math.max(0, state.tick), hz: this.hz, began: this.began };
      begin(clock);
      const { edited } = state;
      let held: string | null = null;
      run(steps, samples, strict, step => {
        const committed = samples.get(step.id);
        if (this.stays(step, committed)) {
          if (!strict && (!step.sink || step.def.background)) {
            const inputs = resolveValues(step, read(step, samples, late));
            const last = committed?.value ?? emptyOutputs(step.outputs);
            samples.set(step.id, { ...committed, inputs, value: committed && step.def.background ? items.carried(step, last, committed.inputs, inputs) : last });
          }
          return;
        }
        const old = (state.observed ?? state.previews)?.get(step.id) ?? committed;
        if (held === null && changed(step, samples, late, clock.tick, old, this.compiled)) {
          const from = keeps(step) ? committed : old;
          const reason = attempt(step, samples, late, old, exact, () => { samples.set(step.id, evaluate(step, read(step, samples, late), from, clock, strict, { edited })); });
          if (hold && reason !== undefined) held = stuckAt(step, reason).message;
        } else if (old) {
          samples.set(step.id, seen(step, samples, late, old));
        }
      });
      state.observed = samples;
      state.previews = undefined;
      return held;
    }

    continuous(steps: readonly Step[], samples: Samples) {
      return steps.some(({ id, def, timeout }) => timeout ? timeout.waiting : !!def.connect && awake(id) || !!samples.get(id)?.timed || !!samples.get(id)?.late || !!samples.get(id)?.passing ||
          !!samples.get(id)?.played);
    }

    turning({ samples, late }: State) {
      return this.loops.some(id => !sameValue(samples.get(id)?.value, late.get(id)));
    }

    watch(ids: readonly string[]) {
      const state = { ...this.state };
      this.observe(state, false, this.demand(ids));
      return state.observed ?? state.samples;
    }

    glance(id: string) {
      return this.watch([id]).get(id);
    }

    advance(seconds: number | null | undefined, options: Options = {}) {
      if (options.hold || (options.mode ?? "live") === "live") return this.work(seconds, options, false);
      const acts: (() => void)[] = watch.acts = [], before = this.steps.map(({ media }) => media.last);
      let stands = false;
      try {
        const batch = this.work(seconds, options, true), whole = !repeats(), trouble = whole && carry(acts);
        if (trouble) throw trouble.error;
        if (batch.progress.steps) tidy(this, batch.state, true);
        stands = whole;
        return batch;
      } finally {
        watch.acts = undefined;
        if (!stands) before.forEach((last, i) => { this.steps[i].media.last = last; });
        settled();
      }
    }

    work(seconds: number | null | undefined, { requested, strict = false, limit = Infinity, skip = false, leap = false,
      hold = false, awake: shown = false, incoming, committed }: Options, exact: boolean) {
      const { hz } = this;
      const nextTick = this.state.tick + 1;
      if (seconds == null && !Number.isSafeInteger(nextTick)) throw RangeError("Simulation time range exceeded");
      const target = seconds == null ? nextTick : tickAt(seconds, hz);
      const base = strict && target < this.state.tick ? initialState() : this.state;
      if (target < base.tick)
        throw RangeError("Simulation time cannot move backwards. Reset before seeking.");
      const state: State = { ...base, samples: new Map(base.samples) };
      if (skip) state.tick = Math.max(state.tick, target);
      const wanted = this.steps;
      let steps = 0, ticks = 1;
      if (leap && target > state.tick) {
        ticks = target - state.tick;
        state.tick = target - 1;
      }
      const late = requested && state.tick === target ? incoming?.(state.samples) ?? [] : [];
      if (late.length) for (const seen of ["observed", "previews"] as const) if (state[seen]) {
        const samples = state[seen] = new Map(state[seen]);
        for (const id of late) samples.delete(id);
      }
      while ((state.held || state.tick < target) && steps < limit) {
        const clock = { tick: state.held ? state.tick : ++state.tick, hz, ticks, began: this.began };
        if (!state.held) {
          incoming?.(state.samples);
          state.late = state.next;
        }
        runTick(wanted, state, base.samples, clock, strict, hold, exact, this.compiled);
        if (state.held) break;
        state.edited = false;
        state.next = this.heldIn(state.samples);
        if (!exact) tidy(this, state, true);
        steps++;
        if (committed?.(state.samples, state.tick / hz)) break;
      }
      const owed = exact && !steps && target === state.tick && wanted.some(({ id }) => state.samples.get(id)?.late);
      if (owed) {
        const due = wanted.filter(step => state.samples.get(step.id)?.late || !keeps(step) && !beside(step, this.compiled));
        const clock = { tick: target, hz, ticks, began: this.began };
        runTick(due, state, base.samples, clock, strict, hold, exact, this.compiled);
        state.next = this.heldIn(state.samples);
      }
      if (steps || owed) state.observed = state.previews = undefined;
      let held = state.held?.message ?? null;
      if (held === null && (state.edited || !steps && (requested || base.observed)) && state.tick >= 0)
        held = this.observe(state, strict, wanted, hold, exact);
      const active = shown || state.tick < 0 || state.edited && this.steps.some(step => keeps(step) || beside(step, this.compiled) || this.heard.has(step.id)) ||
        this.turning(state) || this.continuous(wanted, state.observed ?? state.samples);
      const progress: Progress = {
        reached: state.tick === target && held === null, held, tick: state.tick < 0 ? null : state.tick,
        time: Math.max(0, state.tick) / hz, next: active ? (state.tick + 1) / hz : null,
        steps, ...owed && { io_changed: true },
      };
      return { state, steps: wanted, progress };
    }
  };
};
