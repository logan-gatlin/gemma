((api) => {
  "use strict";
  const { evaluate, crowded, resolveValues, sameValue, emptyOutputs, items, each, holds, begin, tidy } = api;
  const MAX_QUEUED = 65536;
  const MAX_BYTES = 128 * 1024 * 1024;

  function tickAt(time, hz) {
    const nearest = Math.round(time * hz);
    if (!Number.isSafeInteger(nearest) || !Number.isFinite(time) || time < 0)
      throw RangeError("Invalid simulation time");
    const aligned = Math.round(time * 1e9) === Math.round(nearest / hz * 1e9);
    return aligned ? nearest : Math.floor(time * hz);
  }

  function clockAt(tick, hz) {
    return { tick, frame: tick, delta: tick === 0 ? 0 : 1 / hz, simulationHz: hz };
  }

  function initialState() {
    return { tick: -1, samples: new Map(), delays: new DelayQueue() };
  }

  const BUCKETS = 256;
  class DelayQueue {
    constructor(prior) {
      this.buckets = prior ? prior.buckets.slice() : [];
      this.written = new Set();
      this.size = prior?.size ?? 0;
      this.serial = prior?.serial ?? 0;
      this.bytes = prior?.bytes ?? 0;
    }

    writable(tick) {
      const key = tick % BUCKETS;
      if (!this.written.has(key)) {
        this.buckets[key] = new Map(this.buckets[key]);
        this.written.add(key);
      }
      return this.buckets[key];
    }

    store(id, tick, value, serial = ++this.serial) {
      const bucket = this.writable(tick);
      const slot = new Map(bucket.get(tick));
      const replaced = slot.get(id);
      if (replaced && value instanceof Map) value = new Map([...replaced.value, ...value]);
      const bytes = items.weigh(value);
      const size = this.size + (replaced ? 0 : 1), total = this.bytes + bytes - (replaced?.bytes ?? 0);
      if (size > MAX_QUEUED || total > MAX_BYTES) return false;
      this.size = size;
      this.bytes = total;
      slot.set(id, { value, bytes, serial });
      bucket.set(tick, slot);
      return true;
    }

    deliver(tick, samples) {
      const slot = this.buckets[tick % BUCKETS]?.get(tick);
      if (!slot) return;
      this.writable(tick).delete(tick);
      for (const [id, { value, bytes, serial }] of slot) {
        const sample = samples.get(id);
        if (value instanceof Map) samples.set(id, items.arrive(sample, value));
        else if (serial > (sample.arrived ?? 0)) samples.set(id, { ...sample, value, arrived: serial });
        this.bytes -= bytes;
        this.size--;
      }
    }

    each(visit) {
      for (const bucket of this.buckets) if (bucket) for (const slot of bucket.values())
        for (const { value } of slot.values()) visit(value);
    }

    retain(prior, ids) {
      for (const bucket of prior.buckets) {
        if (!bucket) continue;
        for (const [tick, slot] of bucket) {
          for (const [id, { value, serial }] of slot) {
            if (ids.has(id)) this.store(id, tick, value, serial);
          }
        }
      }
    }
  }

  function valueOf(from, samples) {
    return samples.get(from.node)?.value?.[from.port] ?? null;
  }

  function read(step, samples) {
    return step.wires.map(wire => valueOf(wire[1], samples));
  }

  function changed(step, samples, tick, old) {
    if (!old?.raw || step.timeout !== old.timeout || old.passing?.until <= tick) return true;
    if ((old.timed || step.media.timed) && old.tick !== tick) return true;
    return step.wires.some((wire, i) => !sameValue(valueOf(wire[1], samples), old.raw[i]));
  }

  function run(steps, samples, visit) {
    if (each(steps, visit)) each(steps.filter(({ id, timeout }) => timeout && timeout !== samples.get(id)?.timeout), visit);
  }

  function runTick(steps, state, clock, strict, force) {
    const { samples, delays, edited, observed: previews = state.previews } = state;
    const time = clock.tick / clock.simulationHz;
    begin(clock);
    delays.deliver(clock.tick, samples);
    run(steps, samples, step => {
      const old = samples.get(step.id);
      const always = (step.def.everyTick && !old?.rest) || (force && !step.def.background);
      if (!always && !changed(step, samples, clock.tick, old)) return;
      const preview = !always && !step.storage && previews?.get(step.id);
      if (preview && !changed(step, samples, clock.tick, preview)) {
        samples.set(step.id, preview);
        return;
      }
      const sample = evaluate(step, read(step, samples), old, clock, strict, { edited, ticking: true, force });
      sample.waits?.forEach((lanes, due) => delays.store(step.id, due, lanes) || crowded(step, sample, clock, strict));
      if (step.def.delay !== undefined) sample.arrived = sample.delayTicks === 0 ? delays.serial : old?.arrived;
      if (sample.delayTicks > 0) {
        sample.value = old?.value ?? emptyOutputs(step.outputs);
        const prior = old?.delayWindow;
        if (prior && prior.until >= time) sample.delayWindow = prior;
        if (!sameValue(sample.pending, old?.pending ?? emptyOutputs(step.outputs))) {
          const due = clock.tick + sample.delayTicks;
          if (delays.store(step.id, due, sample.pending)) sample.delayWindow = {
            start: sample.delayWindow?.start ?? time,
            until: due / clock.simulationHz,
          };
          else {
            sample.pending = old?.pending;
            crowded(step, sample, clock, strict);
          }
        }
      }
      samples.set(step.id, sample);
    });
  }

  return class Simulation {
    static tickAt = tickAt;

    constructor(plan, hz, prior, compiled = false) {
      this.hz = hz;
      this.plan = plan;
      this.groups = [];
      for (const step of plan.values()) {
        const group = this.groups.at(-1);
        if (step.feedback != null && group?.[0].feedback === step.feedback) group.push(step);
        else this.groups.push([step]);
        const delay = step.def.delay;
        step.storage = step.def.everyTick || !!step.def.connect ||
          (step.def.background && (!compiled || step.def.remembers)) ||
          (delay !== undefined && (step.wired.has(delay) || step.locals[delay] !== 0));
      }
      this.speakers = plan.values().filter(step => step.def.speaker !== undefined).toArray();
      this.history = this.demand(this.speakers.map(step => step.id), false);
      this.state = initialState();
      if (prior) this.reuse(prior);
    }

    reuse(prior) {
      const state = this.state;
      state.tick = prior.state.tick;
      state.edited = true;
      state.delays.serial = prior.state.delays.serial;
      state.previews = new Map();
      const previews = prior.state.observed ?? prior.state.previews;
      const retained = new Set();
      for (const group of this.groups) {
        if (group[0].feedback != null && group.some(step => {
          const old = prior.plan.get(step.id);
          return old?.feedback == null || old.def.execute !== step.def.execute ||
            !sameValue(old.bindings, step.bindings) || !sameValue(old.outputs, step.outputs) ||
            !sameValue(old.spread, step.spread);
        })) continue;
        for (const step of group) {
          const old = prior.plan.get(step.id);
          if (!old || (old.feedback != null) !== (step.feedback != null)) continue;
          const preview = previews?.get(step.id);
          if (preview && !step.storage && old.signature === step.signature) state.previews.set(step.id, preview);
          const cache = prior.state.samples.get(step.id);
          if (!cache) continue;
          if (old.signature === step.signature) {
            state.samples.set(step.id, cache);
            retained.add(step.id);
          } else if (step.def.connect ? holds(step) : old.def.execute === step.def.execute &&
              sameValue(old.outputs, step.outputs) && sameValue(old.spread, step.spread)) {
            const rewired = !sameValue(step.bindings, old.bindings);
            if (!rewired && step.storage) retained.add(step.id);
            state.samples.set(step.id, {
              ...cache, raw: undefined, error: step.def.background ? cache.error : undefined,
              value: rewired && step.def.delay !== undefined ? emptyOutputs(step.outputs) : cache.value,
              pending: rewired ? undefined : cache.pending,
              delayWindow: rewired ? undefined : cache.delayWindow,
              previous: rewired && step.def.delay !== undefined ? null : cache.previous,
            });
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

    demand(requested, includeSinks = true) {
      if (!requested) return this.groups;
      const needed = new Set(requested);
      const groups = [];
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

    observe(state, strict, groups) {
      const samples = new Map(state.samples);
      const clock = clockAt(Math.max(0, state.tick), this.hz);
      begin(clock);
      const { edited } = state;
      run(groups.flat(), samples, step => {
        const committed = samples.get(step.id);
        const bypass = step.delaySource && committed?.delayTicks === 0 && !step.def.everyTick
          && valueOf(step.delaySource, samples) === 0;
        if (step.storage && !bypass) {
          if (!strict && (!step.sink || step.def.background)) {
            const inputs = resolveValues(step, read(step, samples));
            samples.set(step.id, { ...committed, inputs, value: committed?.value ?? emptyOutputs(step.outputs) });
          }
          return;
        }
        const old = (state.observed ?? state.previews)?.get(step.id) ?? committed;
        if (changed(step, samples, clock.tick, old)) {
          samples.set(step.id, evaluate(step, read(step, samples), old, clock, strict, { edited }));
        } else if (old !== committed) {
          samples.set(step.id, old);
        }
      });
      state.observed = samples;
      state.previews = undefined;
    }

    continuous(groups, samples) {
      return groups.some(group => group.some(({ id, def, timeout, media }) => timeout ? timeout.waiting
        : def.everyTick && !samples.get(id)?.rest || !!def.connect || media.timed || !!samples.get(id)?.timed || !!samples.get(id)?.passing ||
          def.speaker !== undefined && samples.get(id)?.value?.[def.speaker] != null));
    }

    glance(id) {
      const state = { ...this.state };
      this.observe(state, false, this.demand([id]));
      return state.observed.get(id);
    }

    advance(seconds, { requested, strict = false, limit = Infinity, skip = false,
      observe = false, awake = false, incoming, committed } = {}) {
      const { hz } = this;
      const nextTick = this.state.tick + 1;
      if (seconds == null && !Number.isSafeInteger(nextTick)) throw RangeError("Simulation time range exceeded");
      const target = seconds == null ? nextTick : tickAt(seconds, hz);
      const base = strict && target < this.state.tick ? initialState() : this.state;
      if (target < base.tick)
        throw RangeError("Simulation time cannot move backwards. Reset before seeking.");
      const state = { ...base, samples: new Map(base.samples), delays: new DelayQueue(base.delays) };
      if (skip) state.tick = Math.max(state.tick, target);
      const groups = this.demand(requested);
      const running = observe ? this.history : groups;
      const order = running.flat();
      let steps = 0;
      if (!running.length && observe) state.tick = target;
      while (state.tick < target && steps < limit) {
        const clock = clockAt(++state.tick, hz);
        incoming?.(state.samples);
        runTick(order, state, clock, strict, strict && seconds == null);
        state.edited = false;
        tidy(this, state);
        steps++;
        if (committed?.(state.samples, state.tick / hz)) break;
      }
      if (steps) {
        state.observed = state.previews = undefined;
      }
      if ((observe || state.edited || (!steps && base.observed)) && state.tick >= 0)
        this.observe(state, strict, groups);
      const active = awake || state.delays.size || state.tick < 0 || (state.edited && this.history.length) ||
        this.continuous(groups, state.observed ?? state.samples);
      return { state, groups, progress: {
        reached: state.tick === target, tick: state.tick < 0 ? null : state.tick,
        time: Math.max(0, state.tick) / hz, next: active ? (state.tick + 1) / hz : null,
        steps, queued: state.delays.size,
      } };
    }
  };
})
