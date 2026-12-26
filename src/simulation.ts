import type { Clock, Fault, Given, Io, Mode, Plan, Results, Sample, Samples, Source, Step, Steps, Values } from "./types.ts";

export interface Options {
  readonly requested?: readonly string[]; readonly strict?: boolean; readonly limit?: number; readonly skip?: boolean; readonly leap?: boolean; readonly observe?: boolean; readonly hold?: boolean; readonly awake?: boolean; readonly before?: boolean; readonly mode?: Mode;
  incoming?(samples: Samples): readonly string[]; committed?(samples: Samples, time: number): unknown;
}
export interface Progress {
  readonly reached: boolean; readonly held: boolean; readonly tick: number | null; readonly time: number; next: number | null; readonly steps: number;
  listening?: boolean; io_changed?: boolean; running?: number; look?: number;
}
interface Surroundings extends Pick<Steps, "evaluate" | "carry" | "stuckAt" | "resolveValues" | "each" | "items">, Pick<Values, "sameValue" | "emptyOutputs" | "portioned">, Pick<Io, "holds" | "awake">, Pick<Given, "troubleOf" | "watch"> {
  begin(clock: Clock, ...seen: readonly (Samples | undefined)[]): void; repeats(): boolean; settled(): void; outdated(id: string): boolean; tidy(sim: object, state: object, waits: boolean): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { evaluate, carry, stuckAt, resolveValues, sameValue, emptyOutputs, portioned, items, each, holds, awake, begin, repeats, settled, outdated, tidy, troubleOf, watch } = api;

  function tickAt(time: number, hz: number) {
    const nearest = Math.round(time * hz);
    if (!Number.isSafeInteger(nearest) || !Number.isFinite(time) || time < 0)
      throw RangeError("Invalid simulation time");
    const aligned = Math.round(time * 1e9) === Math.round(nearest / hz * 1e9);
    return aligned ? nearest : Math.floor(time * hz);
  }

  function clockAt(tick: number, hz: number, began: number | null, ticks = 1): Clock {
    return { tick, delta: tick === 0 ? 0 : ticks / hz, simulationHz: hz, began };
  }

  type Past = ReadonlyMap<string, Results | undefined>;
  interface State {
    tick: number; readonly samples: Samples; late: Past; next: Past; edited?: boolean; observed?: Samples; previews?: Samples; before?: Samples; held?: Step; readonly force?: boolean;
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

  function attempt(step: Step, samples: Samples, old: Sample | undefined, tick: number, exact: boolean, visit: () => void) {
    try {
      visit();
    } catch (error) {
      const { passing, message } = troubleOf(error);
      if (passing !== "late") throw error;
      if (exact) throw stuckAt(step, message);
      samples.set(step.id, { ...old ?? { inputs: step.fixed, value: emptyOutputs(step.outputs), previous: null }, passing: { late: true, trouble: error as Fault, until: tick } });
    }
  }

  function changed(step: Step, samples: Samples, past: Past, tick: number, old: Sample | undefined) {
    const raw = old?.raw;
    if (!raw || step.timeout !== old.timeout || old.passing && old.passing.until <= tick || old.due !== undefined && old.due <= tick) return true;
    if ((old.timed || step.media.timed) && old.tick !== tick || watch.acts && outdated(step.id)) return true;
    return step.wires.some((wire, i) => !sameValue(valueOf(wire[1], samples, past), raw[i]));
  }

  function run(steps: readonly Step[], samples: Samples, visit: (step: Step) => void) {
    if (each(steps, visit)) each(steps.filter(({ id, timeout }) => timeout && timeout !== samples.get(id)?.timeout), visit);
  }

  const isHeld = ({ id }: Step, samples: Samples) => !!samples.get(id)?.passing?.trouble;

  function runTick(steps: readonly Step[], state: State, clock: Clock, strict: boolean, force: boolean, hold: boolean, exact: boolean) {
    const { samples, late, edited, observed: previews = state.previews, held } = state;
    begin(clock, samples, previews);
    state.held = undefined;
    const visit = (step: Step) => {
      const old = samples.get(step.id);
      const always = (step.def.everyTick && !old?.rest) || (force && !step.def.background);
      if (!always && !changed(step, samples, late, clock.tick, old)) return;
      const preview = !always && !step.storage && !step.def.connect && previews?.get(step.id);
      if (preview && !changed(step, samples, late, clock.tick, preview)) {
        samples.set(step.id, preview);
        return;
      }
      samples.set(step.id, evaluate(step, read(step, samples, late), old, clock, strict, { edited, ticking: true, force }));
    };
    run(steps, samples, step => {
      if (state.held || (step.index ?? 0) < (held?.index ?? 0)) return;
      attempt(step, samples, samples.get(step.id), clock.tick, exact, () => visit(step));
      if (hold && isHeld(step, samples)) state.held = step;
    });
  }

  const deepOf = ({ spread }: Step, name: string) => spread.filter(ports => ports.includes(name)).length;

  return class Simulation {
    static tickAt = tickAt;
    hz: number;
    plan: Plan;
    began: number | null;
    busy?: string | null;
    state: State;
    readonly steps: readonly Step[];
    readonly loops: readonly string[];
    readonly speakers: readonly Step[];
    readonly drivers: readonly Step[];
    readonly sounds: boolean;
    readonly history: readonly Step[];

    constructor(plan: Plan, hz: number, prior?: Simulation, compiled = false) {
      this.hz = hz;
      this.plan = plan;
      this.began = null;
      this.steps = [...plan.values()];
      this.loops = this.steps.filter(({ held }) => held.length).map(({ id }) => id);
      for (const step of this.steps)
        step.storage = step.def.everyTick || step.def.remembers || !!step.def.connect && !step.def.answers || step.def.background && !compiled;
      this.speakers = plan.values().filter(step => step.def.speaker).toArray();
      this.drivers = plan.values().filter(step => step.def.drives).toArray();
      const ears = compiled ? plan.values().filter(step => JSON.stringify(step.shapes).includes('"sound"')).toArray() : [];
      this.sounds = this.speakers.length + ears.length > 0;
      this.history = this.demand([...this.speakers, ...this.drivers, ...ears].map(step => step.id), false);
      this.state = initialState();
      if (prior) this.reuse(prior);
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
          if (preview) previews.set(step.id, preview);
          if (cache) state.samples.set(step.id, cache);
          continue;
        }
        const empty: Sample = { value: emptyOutputs(step.outputs), previous: null };
        const ports = Object.keys(step.outputs), both = ports.filter(name => old.outputs[name]);
        const goesOn = old.def.execute === step.def.execute && sameValue(old.spread, step.spread) && (both.length || !ports.length) &&
          both.every(name => sameValue(old.outputs[name], step.outputs[name]));
        const carried = (sample: Sample): Sample => ({
          ...sample, value: portioned(step.outputs, sample.value), stood: sample.stood && { ...sample.stood, value: portioned(step.outputs, sample.stood.value) }, raw: undefined, came: undefined, error: step.def.background ? sample.error : undefined,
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

    demand(requested?: (readonly string[]), includeSinks = true): readonly Step[] {
      if (!requested) return this.steps;
      const needed = new Set([...requested, ...this.loops]), steps: Step[] = [];
      for (const step of this.steps.toReversed()) {
        if (!(step.storage || (includeSinks && step.sink) || needed.has(step.id))) continue;
        steps.push(step);
        for (const [, from] of step.wires) needed.add(from.node);
      }
      return steps.reverse();
    }

    observe(state: State, strict: boolean, steps: readonly Step[], hold = false, exact = strict): boolean {
      const samples = new Map(state.samples), { late } = state;
      const clock = clockAt(Math.max(0, state.tick), this.hz, this.began);
      begin(clock);
      const { edited } = state;
      let held = false;
      function visit(step: Step, committed: Sample | undefined, old: Sample | undefined) {
        if (step.storage) {
          if (!strict && (!step.sink || step.def.background)) {
            const inputs = resolveValues(step, read(step, samples, late));
            const { value = emptyOutputs(step.outputs), stood } = committed ?? {};
            samples.set(step.id, { ...committed, inputs, value: stood ? items.carried(step, stood.value, stood.inputs, inputs) : value });
          }
          return;
        }
        if (!held && changed(step, samples, late, clock.tick, old)) {
          samples.set(step.id, evaluate(step, read(step, samples, late), old, clock, strict, { edited }));
        } else if (old && old !== committed) {
          samples.set(step.id, old);
        }
      }
      run(steps, samples, step => {
        const committed = samples.get(step.id), before = state.before?.get(step.id), taken = committed?.came && !committed.raw && before?.came === committed.came;
        const old = step.storage ? committed : (state.observed ?? state.previews)?.get(step.id) ?? (taken ? before : committed ?? before);
        attempt(step, samples, old, clock.tick, exact, () => visit(step, committed, old));
        held ||= hold && isHeld(step, samples);
      });
      state.observed = samples;
      state.previews = state.before = undefined;
      return held;
    }

    continuous(steps: readonly Step[], samples: Samples) {
      return steps.some(({ id, def, timeout, media }) => timeout ? timeout.waiting
        : def.everyTick && !samples.get(id)?.rest || !!def.connect && awake(id) || media.timed || !!samples.get(id)?.timed || !!samples.get(id)?.passing ||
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
      if ((options.mode ?? "live") === "live") return this.work(seconds, options, false);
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
      observe = false, hold = false, awake: shown = false, incoming, committed }: Options, exact: boolean) {
      const { hz } = this;
      const nextTick = this.state.tick + 1;
      if (seconds == null && !Number.isSafeInteger(nextTick)) throw RangeError("Simulation time range exceeded");
      const target = seconds == null ? nextTick : tickAt(seconds, hz);
      const base = strict && target < this.state.tick ? initialState() : this.state;
      if (target < base.tick)
        throw RangeError("Simulation time cannot move backwards. Reset before seeking.");
      const state: State = { ...base, samples: new Map(base.samples) };
      if (skip) state.tick = Math.max(state.tick, target);
      const wanted = this.demand(requested);
      const running = observe ? this.history : wanted;
      let steps = 0, ticks = 1;
      if (leap && target > state.tick) {
        ticks = target - state.tick;
        state.tick = target - 1;
      }
      if (!running.length && observe) state.tick = target;
      const late = !steps && observe && state.tick === target ? incoming?.(state.samples) ?? [] : [];
      if (late.length) for (const seen of ["observed", "previews"] as const) if (state[seen]) {
        const samples = state[seen] = new Map(state[seen]);
        for (const id of late) samples.delete(id);
      }
      while ((state.held || state.tick < target) && steps < limit) {
        const clock = clockAt(state.held ? state.tick : ++state.tick, hz, this.began, ticks);
        if (!state.held) {
          incoming?.(state.samples);
          state.late = state.next;
        }
        runTick(running, state, clock, strict, strict && seconds == null, hold, exact);
        if (state.held) break;
        state.edited = false;
        state.next = this.heldIn(state.samples);
        if (!exact) tidy(this, state, true);
        steps++;
        if (committed?.(state.samples, state.tick / hz)) break;
      }
      const owed = exact && !steps && target === state.tick && running.some(step => isHeld(step, state.samples));
      if (owed) {
        runTick(running.filter(step => !step.storage || isHeld(step, state.samples)), state, clockAt(target, hz, this.began, ticks), strict, false, hold, exact);
        state.next = this.heldIn(state.samples);
      }
      if (steps || owed) {
        state.before = observe ? state.observed ?? state.previews ?? state.before : undefined;
        state.observed = state.previews = undefined;
      }
      let held = !!state.held;
      if (!held && (observe && state.tick === target || state.edited || (!steps && base.observed)) && state.tick >= 0)
        held = this.observe(state, strict, wanted, hold, exact);
      const active = shown || state.tick < 0 || (state.edited && this.history.length) ||
        this.turning(state) || this.continuous(wanted, state.observed ?? state.samples);
      const progress: Progress = {
        reached: state.tick === target && !held, held, tick: state.tick < 0 ? null : state.tick,
        time: Math.max(0, state.tick) / hz, next: active ? (state.tick + 1) / hz : null,
        steps, ...owed && { io_changed: true },
      };
      return { state, steps: wanted, progress };
    }
  };
};
