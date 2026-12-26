import type { Clock, Io, Lane, Lanes, Plan, Sample, Samples, Source, Step, Steps, Values } from "./types.ts";

type Entry = readonly [token: object, lane: Lane];
interface Slot { readonly value: Lanes; readonly bytes: number }
type Bucket = Map<number, Map<string, Slot>>;
export interface Options {
  readonly requested?: readonly string[]; readonly strict?: boolean; readonly limit?: number; readonly skip?: boolean; readonly leap?: boolean; readonly observe?: boolean; readonly hold?: boolean; readonly awake?: boolean; readonly before?: boolean;
  incoming?(samples: Samples): readonly string[]; committed?(samples: Samples, time: number): unknown;
}
export interface Progress {
  readonly reached: boolean; readonly held: boolean; readonly tick: number | null; readonly time: number; next: number | null; readonly steps: number; readonly queued: number;
  listening?: boolean; io_changed?: boolean; running?: number; look?: number;
}
interface Surroundings extends Pick<Steps, "evaluate" | "resolveValues" | "each" | "items">, Pick<Values, "sameValue" | "emptyOutputs" | "portioned">, Pick<Io, "holds" | "awake"> {
  begin(clock: Clock): void; crowded(count: number, bytes: number): boolean; tidy(sim: object, state: object): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { evaluate, resolveValues, sameValue, emptyOutputs, portioned, items, each, holds, awake, begin, tidy, crowded } = api;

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

  const newer = (entries: readonly Lane[]) => entries.filter(({ serial }, i) => entries.every((other, k) => k >= i || other.serial < serial));

  function outcome(entries: readonly Lane[]) {
    const last = entries[entries.length - 1], fired = entries.findLast(({ value }) => Object.values(value).includes(true));
    return !fired || fired === last || sameValue(fired.value, last.value) ? [last] : [fired, last];
  }

  interface State {
    tick: number; readonly samples: Samples; delays: DelayQueue; edited?: boolean; observed?: Samples; previews?: Samples; before?: Samples; held?: Step; readonly force?: boolean;
  }

  function initialState(): State {
    return { tick: -1, samples: new Map(), delays: new DelayQueue() };
  }

  const BUCKETS = 256;
  class DelayQueue {
    readonly buckets: (Bucket | undefined)[];
    readonly written: Set<number>;
    size: number;
    bytes: number;
    constructor(prior?: DelayQueue) {
      this.buckets = prior ? prior.buckets.slice() : [];
      this.written = new Set();
      this.size = prior?.size ?? 0;
      this.bytes = prior?.bytes ?? 0;
    }

    get full() { return crowded(this.size, this.bytes); }

    writable(tick: number): Bucket {
      const key = tick % BUCKETS, known = this.buckets[key];
      if (known && this.written.has(key)) return known;
      this.written.add(key);
      return this.buckets[key] = new Map(known);
    }

    store(id: string, tick: number, value: Lanes) {
      const bucket = this.writable(tick);
      const slot = new Map(bucket.get(tick));
      const replaced = slot.get(id);
      if (replaced) value = new Map([...replaced.value, ...value]);
      const bytes = items.weigh(value);
      this.bytes += bytes - (replaced?.bytes ?? 0);
      if (!replaced) this.size++;
      slot.set(id, { value, bytes });
      bucket.set(tick, slot);
    }

    deliver(tick: number, samples: Samples) {
      const slot = this.buckets[tick % BUCKETS]?.get(tick);
      if (!slot) return;
      this.writable(tick).delete(tick);
      for (const [id, { value, bytes }] of slot) {
        const sample = samples.get(id);
        if (sample) samples.set(id, items.arrive(sample, value));
        this.bytes -= bytes;
        this.size--;
      }
    }

    gather(tick: number) {
      const past: (readonly [due: number, slot: ReadonlyMap<string, Slot>])[] = [];
      for (const bucket of this.buckets) for (const [due, slot] of bucket ?? []) if (due <= tick) past.push([due, slot]);
      const waiting = new Map<string, Slot[]>();
      for (const [due, slot] of past.sort(([a], [b]) => a - b)) {
        this.writable(due).delete(due);
        for (const [id, entry] of slot) {
          this.bytes -= entry.bytes;
          this.size--;
          const known = waiting.get(id);
          if (known) known.push(entry);
          else waiting.set(id, [entry]);
        }
      }
      for (const [id, entries] of waiting) {
        const lanes = new Map<object, readonly Lane[]>();
        for (const { value } of entries) for (const [token, lane] of value) lanes.set(token, [...lanes.get(token) ?? [], lane]);
        const ends = lanes.entries().map(([token, lane]) => outcome(newer(lane)).map((entry): Entry => [token, entry])).toArray();
        const turns = [0, 1].map(i => new Map(ends.flatMap(end => end[i] ? [end[i]] : []))).filter(({ size }) => size);
        this.schedule(id, tick, turns);
      }
    }

    schedule(id: string, tick: number, [now, then]: readonly Lanes[]) {
      this.store(id, tick, now);
      if (!then) return;
      const next = this.buckets[(tick + 1) % BUCKETS]?.get(tick + 1)?.get(id);
      this.store(id, tick + 1, new Map([...then, ...next?.value ?? []]));
    }

    each(visit: (value: Lanes) => void) {
      for (const bucket of this.buckets) if (bucket) for (const slot of bucket.values())
        for (const { value } of slot.values()) visit(value);
    }

    retain(prior: DelayQueue, ids: ReadonlySet<string>) {
      for (const bucket of prior.buckets) {
        if (!bucket) continue;
        for (const [tick, slot] of bucket) {
          for (const [id, { value }] of slot) {
            if (ids.has(id)) this.store(id, tick, value);
          }
        }
      }
    }
  }

  function valueOf(from: Source, samples: Samples) {
    return samples.get(from.node)?.value?.[from.port] ?? null;
  }

  function read(step: Step, samples: Samples) {
    return step.wires.map(wire => valueOf(wire[1], samples));
  }

  const waits = (sample?: Sample) => sample?.passing?.come?.() === false;

  function changed(step: Step, samples: Samples, tick: number, old: Sample | undefined) {
    if (waits(old)) return false;
    const raw = old?.raw;
    if (!raw || step.timeout !== old.timeout || old.passing && old.passing.until <= tick || old.due !== undefined && old.due <= tick) return true;
    if ((old.timed || step.media.timed) && old.tick !== tick) return true;
    return step.wires.some((wire, i) => !sameValue(valueOf(wire[1], samples), raw[i]));
  }

  function run(steps: readonly Step[], samples: Samples, visit: (step: Step) => void) {
    if (each(steps, visit)) each(steps.filter(({ id, timeout }) => timeout && timeout !== samples.get(id)?.timeout), visit);
  }

  const isHeld = ({ id, storage, spread }: Step, samples: Samples) => !!samples.get(id)?.passing?.trouble && !(storage && spread.length);

  function runTick(steps: readonly Step[], state: State, clock: Clock, strict: boolean, force: boolean, hold: boolean) {
    const { samples, delays, edited, observed: previews = state.previews, held } = state;
    begin(clock);
    if (!held) delays.deliver(clock.tick, samples);
    state.held = undefined;
    const visit = (step: Step) => {
      const old = samples.get(step.id);
      const always = !waits(old) && ((step.def.everyTick && !old?.rest) || (force && !step.def.background));
      if (!always && !changed(step, samples, clock.tick, old)) return;
      const preview = !always && !step.storage && !step.def.connect && previews?.get(step.id);
      if (preview && !changed(step, samples, clock.tick, preview)) {
        samples.set(step.id, preview);
        return;
      }
      const sample = evaluate(step, read(step, samples), old, clock, strict, { edited, ticking: true, force, full: delays.full });
      sample.waits?.forEach((lanes, due) => delays.store(step.id, due, lanes));
      samples.set(step.id, sample);
    };
    run(steps, samples, step => {
      if (state.held || (step.index ?? 0) < (held?.index ?? 0)) return;
      visit(step);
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
    readonly groups: Step[][];
    readonly speakers: readonly Step[];
    readonly drivers: readonly Step[];
    readonly sounds: boolean;
    readonly history: readonly (readonly Step[])[];

    constructor(plan: Plan, hz: number, prior?: Simulation, compiled = false) {
      this.hz = hz;
      this.plan = plan;
      this.began = null;
      this.groups = [];
      for (const step of plan.values()) {
        const group = this.groups[this.groups.length - 1];
        if (step.feedback != null && group?.[0].feedback === step.feedback) group.push(step);
        else this.groups.push([step]);
        const delay = step.def.delay;
        step.storage = step.def.everyTick || step.def.remembers || !!step.def.connect && !step.def.answers ||
          (step.def.background && !compiled) ||
          (delay !== undefined && (step.wired.has(delay) || step.locals[delay] !== 0));
      }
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
      const previews: Samples = state.previews = new Map(), retained = new Set<string>();
      for (const group of this.groups) {
        if (group[0].feedback != null && group.some(step => {
          const old = prior.plan.get(step.id);
          return old?.feedback == null || old.def.execute !== step.def.execute ||
            !sameValue(old.bindings, step.bindings) || !sameValue(old.outputs, step.outputs) ||
            !sameValue(old.spread, step.spread);
        })) continue;
        for (const step of group) {
          const old = prior.plan.get(step.id), cache = prior.state.samples.get(step.id), preview = shown.get(step.id);
          if (!old || (old.feedback != null) !== (step.feedback != null)) continue;
          if (old.signature === step.signature) {
            if (preview) previews.set(step.id, preview);
            if (!cache) continue;
            state.samples.set(step.id, cache);
            retained.add(step.id);
            continue;
          }
          const rewired = !sameValue(step.bindings, old.bindings), empty: Sample = { value: emptyOutputs(step.outputs), previous: null };
          const ports = Object.keys(step.outputs), both = ports.filter(name => old.outputs[name]);
          const goesOn = old.def.execute === step.def.execute && sameValue(old.spread, step.spread) && (both.length || !ports.length) &&
            both.every(name => sameValue(old.outputs[name], step.outputs[name]));
          const carried = (sample: Sample): Sample => ({
            ...sample, value: portioned(step.outputs, sample.value), raw: undefined, came: undefined, error: step.def.background ? sample.error : undefined,
            ...rewired && step.def.delay !== undefined && empty,
          });
          if (preview?.inputs && old.def.execute === step.def.execute) {
            const inputs = Object.fromEntries(Object.entries(preview.inputs).map(([name, value]) =>
              [name, sameValue(old.shapes[name], step.shapes[name]) && deepOf(old, name) === deepOf(step, name) ? value : null]));
            previews.set(step.id, { ...goesOn ? carried(preview) : empty, inputs });
          }
          if (cache && (step.def.connect ? holds(step) : goesOn)) {
            state.samples.set(step.id, carried(cache));
            if (!rewired && step.storage) retained.add(step.id);
          }
        }
      }
      if (prior.state.delays.size) {
        const removed = prior.groups.some(group => group.some(step =>
          step.def.delay !== undefined && !retained.has(step.id)));
        if (removed) state.delays.retain(prior.state.delays, retained);
        else state.delays = prior.state.delays;
      }
    }

    demand(requested?: (readonly string[]), includeSinks = true): readonly (readonly Step[])[] {
      if (!requested) return this.groups;
      const needed = new Set(requested);
      const groups: (readonly Step[])[] = [];
      for (let i = this.groups.length - 1; i >= 0; i--) {
        const group = this.groups[i];
        if (!group.some(step => step.storage || (includeSinks && step.sink) || needed.has(step.id))) continue;
        groups.push(group);
        for (const step of group) {
          for (const [, from] of step.wires) needed.add(from.node);
        }
      }
      return groups.reverse();
    }

    observe(state: State, strict: boolean, groups: readonly (readonly Step[])[], hold = false): boolean {
      const samples = new Map(state.samples);
      const clock = clockAt(Math.max(0, state.tick), this.hz, this.began);
      begin(clock);
      const { edited } = state;
      let held = false;
      run(groups.flat(), samples, step => {
        const committed = samples.get(step.id);
        const bypass = step.delaySource && (committed?.previous?.state as { readonly ticks?: number } | null | undefined)?.ticks === 0 && !step.def.everyTick && !step.def.remembers
          && valueOf(step.delaySource, samples) === 0;
        if (step.storage && !bypass) {
          if (!strict && (!step.sink || step.def.background)) {
            const inputs = resolveValues(step, read(step, samples));
            const last = committed?.value ?? emptyOutputs(step.outputs);
            samples.set(step.id, { ...committed, inputs, value: committed && step.def.background ? items.carried(step, last, committed.inputs, inputs) : last });
          }
          return;
        }
        const before = state.before?.get(step.id), taken = committed?.came && !committed.raw && before?.came === committed.came;
        const old = (state.observed ?? state.previews)?.get(step.id) ?? (taken ? before : committed ?? before);
        if (!held && changed(step, samples, clock.tick, old)) {
          samples.set(step.id, evaluate(step, read(step, samples), old, clock, strict, { edited }));
        } else if (old && old !== committed) {
          samples.set(step.id, old);
        }
        held ||= hold && isHeld(step, samples);
      });
      state.observed = samples;
      state.previews = state.before = undefined;
      return held;
    }

    continuous(groups: readonly (readonly Step[])[], samples: Samples) {
      return groups.some(group => group.some(({ id, def, timeout, media }) => timeout ? timeout.waiting
        : def.everyTick && !samples.get(id)?.rest || !!def.connect && awake(id) || media.timed || !!samples.get(id)?.timed || !!samples.get(id)?.passing ||
          !!samples.get(id)?.played));
    }

    watch(ids: readonly string[]) {
      const state = { ...this.state };
      this.observe(state, false, this.demand(ids));
      return state.observed ?? state.samples;
    }

    glance(id: string) {
      return this.watch([id]).get(id);
    }

    advance(seconds: number | null | undefined, { requested, strict = false, limit = Infinity, skip = false, leap = false,
      observe = false, hold = false, awake: shown = false, incoming, committed }: Options = {}) {
      const { hz } = this;
      const nextTick = this.state.tick + 1;
      if (seconds == null && !Number.isSafeInteger(nextTick)) throw RangeError("Simulation time range exceeded");
      const target = seconds == null ? nextTick : tickAt(seconds, hz);
      const base = strict && target < this.state.tick ? initialState() : this.state;
      if (target < base.tick)
        throw RangeError("Simulation time cannot move backwards. Reset before seeking.");
      const state: State = { ...base, samples: new Map(base.samples), delays: new DelayQueue(base.delays) };
      if (skip) state.tick = Math.max(state.tick, target);
      const groups = this.demand(requested);
      const running = observe ? this.history : groups;
      const order = running.flat();
      let steps = 0, ticks = 1;
      if (leap && target > state.tick) {
        ticks = target - state.tick;
        state.tick = target - 1;
        state.delays.gather(target);
      }
      if (!running.length && observe) state.tick = target;
      const late = !steps && observe && state.tick === target ? incoming?.(state.samples) ?? [] : [];
      if (late.length) for (const seen of ["observed", "previews"] as const) if (state[seen]) {
        const samples = state[seen] = new Map(state[seen]);
        for (const id of late) samples.delete(id);
      }
      while ((state.held || state.tick < target) && steps < limit) {
        const clock = clockAt(state.held ? state.tick : ++state.tick, hz, this.began, ticks);
        if (!state.held) incoming?.(state.samples);
        runTick(order, state, clock, strict, strict && seconds == null, hold);
        if (state.held) break;
        state.edited = false;
        tidy(this, state);
        steps++;
        if (committed?.(state.samples, state.tick / hz)) break;
      }
      if (steps) {
        state.before = observe ? state.observed ?? state.previews ?? state.before : undefined;
        state.observed = state.previews = undefined;
      }
      let held = !!state.held;
      if (!held && (observe && state.tick === target || state.edited || (!steps && base.observed)) && state.tick >= 0)
        held = this.observe(state, strict, groups, hold);
      const active = shown || !!state.delays.size || state.tick < 0 || (state.edited && this.history.length) ||
        this.continuous(groups, state.observed ?? state.samples);
      const progress: Progress = {
        reached: state.tick === target && !held, held, tick: state.tick < 0 ? null : state.tick,
        time: Math.max(0, state.tick) / hz, next: active ? (state.tick + 1) / hz : null,
        steps, queued: state.delays.size,
      };
      return { state, groups, progress };
    }
  };
};
