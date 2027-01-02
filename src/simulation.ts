import type { Clock, FrameRate, Given, Mode, Pictures, Plan, Results, Sample, Samples, Source, Step, Steps, Values } from "./types.ts";

export interface Options {
  readonly seek?: boolean;
  readonly play?: { readonly id: string; readonly value: number };
  readonly scope?: string; readonly document?: Plan; readonly intake?: ReadonlyMap<Source, unknown>;
  readonly admitted?: Plan; readonly requested?: readonly string[]; readonly strict?: boolean; readonly limit?: number; readonly hold?: boolean; readonly awake?: boolean; readonly before?: boolean; readonly mode?: Mode;
  committed?(samples: Samples, time: number): unknown;
}
export interface Progress {
  readonly reached: boolean; readonly held: string | null; readonly tick: number | null; readonly time: number; next: number | null; readonly steps: number;
  io_changed?: boolean; tick_input?: boolean; running?: number; look?: number;
}
interface Surroundings extends Pick<Pictures, "failedIn" | "isPicture">, Pick<Steps, "evaluate" | "stuckAt" | "resolveValues" | "each">, Pick<Values, "sameValue" | "emptyOutputs" | "portioned">, Pick<Given, "troubleOf" | "clocks" | "Retold" | "watch"> {
  away(step: Step): boolean; arrange(steps: readonly Step[], tick: number): readonly Step[]; before(step: Step): readonly string[] | undefined; stale(files?: Sample["files"]): boolean; behind(step: Step, files?: Sample["files"]): boolean;
  detached(id: string, maker: string, message: string): boolean; live(): Plan; waiting(): boolean; loading(): boolean; reading(): () => boolean; begin(clock: Clock, scope: string | undefined, ...seen: readonly (Samples | undefined)[]): void; outdated(files?: Sample["files"]): boolean; tidy(sim: object, state: object, waits: boolean): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { failedIn, evaluate, Retold, watch, stuckAt, resolveValues, sameValue, emptyOutputs, portioned, each, begin, outdated, tidy, troubleOf, clocks } = api;

  function tickAt(time: number, hz: number, rate?: FrameRate) {
    const nearest = Math.round(time * hz);
    if (!Number.isSafeInteger(nearest) || !Number.isFinite(time) || time < 0)
      throw RangeError("Invalid simulation time");
    const aligned = Math.round(time * 1e9) === Math.round((rate ? nearest * rate[1] / rate[0] : nearest / hz) * 1e9);
    return aligned ? nearest : Math.floor(time * hz);
  }

  interface Past extends ReadonlyMap<string, Results | undefined> { readonly intake?: ReadonlyMap<Source, unknown> }
  interface State {
    clock: Clock; changed?: Set<string>; retry?: ReadonlySet<string>; readonly samples: Samples; late: Past; next: Past; edited?: boolean; observed?: Samples; previews?: Samples; held?: { id: string; message: string };
  }

  function initialState(hz: number): State {
    return { clock: clocks.fixed(-1, hz), samples: new Map(), late: new Map(), next: new Map() };
  }

  function valueOf(from: Source, samples: Samples, past: Past) {
    if (from.via && past.intake) return past.intake.get(from);
    const { node, port, late } = from;
    return (late ? past.get(node) : samples.get(node)?.value)?.[port];
  }

  function read(step: Step, samples: Samples, past: Past) {
    return step.wires.map(wire => valueOf(wire[1], samples, past));
  }

  const beside = ({ def }: Step, compiled = false) => def.background && !compiled;
  const keeps = ({ media }: Step) => media.remembers !== false;

  function changed(step: Step, samples: Samples, past: Past, tick: number, old: Sample, exact: boolean, edited: boolean, source: Samples) {
    if (step.inside?.some(child => {
      const prior = source.get(child.id);
      return child.def.local?.edited || !prior?.raw || child.timeout !== prior.timeout || prior.timed && prior.tick !== tick || prior.late || (exact ? outdated(prior.files) : api.stale(prior.files))
        || child.wires.some(([, from], i) => !sameValue(valueOf(from, samples, past), prior.raw![i]));
    })) return true;
    const raw = old.raw, { reads } = step.media, all = old.refused || !!old.error || !!old.timeout;
    if (step.def.local?.edited || !raw || old.late || step.timeout !== old.timeout || old.passing && old.passing.until <= tick) return true;
    if (old.timed && old.tick !== tick || (exact ? outdated(old.files) : old.tick !== tick ? api.stale(old.files) : edited && api.behind(step, old.files))) return true;
    for (let i = 0; i < raw.length; i++) {
      const [name, from] = step.wires[i], now = valueOf(from, samples, past);
      if (now === raw[i]) continue;
      if ((all || !reads.idle(step.asks[i])) && !sameValue(now, raw[i])) return true;
      if (step.runner.hands.required.has(name) && (now === undefined || raw[i] === undefined || step.unsure.has(name))) return true;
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

  function blame(samples: Samples, error: unknown, changed?: Set<string>) {
    if (!(error instanceof Retold && error.by)) return false;
    const maker = samples.get(error.by);
    if (!maker) return false;
    const failed = failedIn(maker.value, error.by);
    const message = failed?.message ?? error.message, delayed = failed ? undefined : watch.moment?.tick;
    if (maker.error === message && maker.delayed === delayed) return true;
    changed?.add(error.by);
    samples.set(error.by, { ...maker, error: message, delayed });
    return true;
  }

  function checked<T>(values: readonly T[], visit: (value: T) => void, live?: State, detached?: (reader: T, maker: string, message: string) => boolean) {
    let reader: T;
    let fault: Error | undefined;
    watch.blame = (error, preparing) => {
      if (!error.by) return;
      if (!live && !preparing && !detached?.(reader, error.by, error.message)) fault ??= new Retold(error.by + ": " + error.message);
      if (live && error.failed) blame(live.samples, error, live.changed);
    };
    try {
      return each(values, value => {
        reader = value;
        visit(value);
        if (fault) throw fault;
      });
    } catch (error) {
      throw fault ?? error;
    } finally {
      watch.blame = undefined;
    }
  }

  function run(steps: readonly Step[], state: State, strict: boolean, visit: (step: Step) => void) {
    const { samples } = state, live = strict ? undefined : state;
    const detached = (step: Step, maker: string, message: string) => api.detached(step.id, maker, message);
    if (checked(steps, visit, live, detached)) checked(steps.filter(({ id, timeout }) => timeout && timeout !== samples.get(id)?.timeout), visit, live, detached);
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
      if (exact && !api.loading()) throw stuckAt(step, message);
      samples.set(step.id, { ...old ?? { inputs: step.fixed, value: emptyOutputs(step.outputs), previous: null }, late: true });
      return message ?? "";
    }
  }

  function scheduled(plan: Plan, admitted: Plan) {
    const seen = new Set<string>(), order: Step[] = [];
    function visit(id: string) {
      const step = admitted.get(id) ?? plan.get(id);
      if (!step || seen.has(id)) return;
      seen.add(id);
      if (step.host) return visit(step.host.id);
      for (const owner of step.inside ? [step, ...step.inside] : [step]) {
        for (const [, wire] of owner.wires) if (!wire.late) visit(wire.node);
      }
      order.push(step);
    }
    for (const id of plan.keys()) visit(id);
    return order;
  }

  function batches(steps: readonly Step[]) {
    if (!steps.some(({ def }) => def.background)) return [steps];
    const ready = new Map<string, number>(), groups: Step[][] = [];
    for (const step of steps) {
      let stage = 0;
      for (const owner of step.inside ? [step, ...step.inside] : [step])
        for (const [, { node, late }] of owner.wires) if (!late) stage = Math.max(stage, ready.get(node) ?? 0);
      for (const id of api.before(step) ?? []) stage = Math.max(stage, ready.get(id) ?? 0);
      const waits = step.def.background;
      (groups[stage * 2 + Number(!!waits)] ??= []).push(step);
      ready.set(step.id, stage + Number(!!waits));
      for (const child of step.inside ?? []) ready.set(child.id, stage + Number(!!waits));
    }
    return groups.filter(Boolean);
  }

  const stays = (step: Step) => !!step.def.local?.memory || step.def.saves || step.def.background || step.inside?.some(child => child.def.local?.memory || child.def.saves || child.def.background);

  const prepared = new WeakMap<readonly Step[], ReturnType<typeof batches>>();
  function* runTick(steps: readonly Step[], state: State, from: Samples, strict: boolean, hold: boolean, exact: boolean, plan: Plan | undefined, preview?: "look" | "edit", admitted?: Plan, scope?: string, play?: Options["play"]) {
    const { samples, clock, late, edited, observed: previews = state.previews, held } = state;
    if (preview) begin(clock, scope);
    else begin(clock, scope, samples, previews);
    const order = api.arrange(steps, clock.tick);
    let groups = prepared.get(order);
    if (!groups) prepared.set(order, groups = batches(order));
    let resume = held?.id;
    state.held = undefined;
    let skipped: Set<string> | undefined = held && state.retry ? new Set(state.retry) : undefined;
    const skip = (id: string) => { (skipped ??= new Set()).add(id); };
    const still = (step: Step, sample: Sample | undefined, source = samples) => {
      if (!sample || admitted?.has(step.id) || state.retry?.has(step.id) || changed(step, samples, late, clock.tick, sample, exact, !!preview && !!edited, source)) return;
      if (source !== samples && step.inside) for (const { id } of step.inside) {
        const child = source.get(id)!;
        if (child !== samples.get(id)) {
          samples.set(id, child);
          state.changed?.add(id);
        }
      }
      return seen(step, samples, late, sample);
    };
    const how: Parameters<typeof evaluate>[5] = { edited, ticking: !preview, plan, exact, scope, play };
    for (const group of groups) {
      let later: Map<Step, () => Sample | undefined> | undefined;
      const visit = (step: Step, finish?: () => Sample | undefined) => {
        if (api.away(step)) return;
        if (resume === step.id) resume = undefined;
        if (resume || state.held && !finish || preview && state.retry?.has(step.id)) return;
        if (!finish && skipped && step.wires.some(([, wire]) => !wire.late && skipped!.has(wire.node))) return skip(step.id);
        if ((!finish || !step.def.background) && plan && plan !== api.live()) {
          const current = api.live().get(step.id);
          if (!current || current.entry.owner !== step.entry.owner || current.def.request !== step.def.request || current.def.local !== step.def.local || !sameValue(current.outputs, step.outputs)) return skip(step.id);
        }
        const { id } = step, committed = samples.get(id);
        const observed = preview && previews?.get(id), old = observed ?? committed;
        if (preview && stays(step) && !(step.def.background && !step.def.local?.memory && !step.def.generator && preview === "edit")) {
          if (!strict) {
            const inputs = resolveValues(step, read(step, samples, late));
            const shown = step.def.background ? old : committed;
            samples.set(id, { ...shown, inputs, value: shown?.value ?? emptyOutputs(step.outputs) });
          }
          return;
        }
        const reason = attempt(step, samples, late, old, exact && !plan, () => {
          const ahead = !preview && previews && (!step.def.background || !keeps(step)) && (!keeps(step) || old === from.get(id)) ? previews.get(id) : undefined;
          const value = finish ? finish() : still(step, old, observed ? previews : samples) ?? still(step, ahead, previews) ?? evaluate(step, read(step, samples, late), preview ? committed : old, clock, strict,
            step.inside ? { ...how, calls: { clock, edited, read: child => read(child, samples, late), samples, changed: state.changed, finish: new Map() } } : how);
          if (typeof value === "function") {
            (later ??= new Map()).set(step, value);
          } else if (value) {
            samples.set(id, value);
          } else skip(id);
        });
        if (state.changed && samples.get(id) !== committed) state.changed.add(id);
        if ((hold || exact || api.loading()) && reason !== undefined) state.held ??= { id, message: stuckAt(step, reason).message };
      };
      run(group, state, strict, visit);
      if (later) {
        yield plan && { plan, state };
        watch.moment = clock;
        run([...later.keys()], state, strict, step => visit(step, later!.get(step)));
      }
      if (state.held) break;
    }
    state.retry = skipped;
  }


  return class Simulation {
    static tickAt = tickAt;
    static checked = checked;
    shutter?: ReturnType<typeof clocks.shutter>;
    lastTick?: number;
    hz: number;
    plan: Plan;
    portrait = false;
    readonly compiled: boolean;
    readonly rate?: FrameRate;
    busy?: string | null;
    state: State;
    readonly steps: readonly Step[];
    readonly loops: readonly string[];

    constructor(plan: Plan, hz: number, prior?: Simulation, rate?: FrameRate) {
      this.hz = hz;
      this.plan = plan;
      this.compiled = !!rate;
      this.rate = rate ?? prior?.rate;
      const all = [...plan.values()];
      this.steps = all.some(step => step.host) ? scheduled(plan, plan) : all;
      this.loops = all.filter(({ held }) => held.length).map(({ id }) => id);
      this.state = initialState(hz);
      if (prior) this.reuse(prior);
    }

    blame(error: unknown) {
      const { samples, observed, previews, changed } = this.state, shown = observed ?? previews;
      if (shown && shown !== samples) blame(shown, error, changed);
      return blame(samples, error, changed);
    }

    reuse(prior: Simulation) {
      this.portrait = prior.portrait;
      this.busy = prior.busy;
      const state = this.state, shown = prior.state.observed ?? prior.state.previews ?? prior.state.samples;
      state.clock = prior.state.clock;
      state.retry = prior.state.retry;
      state.edited = true;
      const previews: Samples = state.previews = new Map();
      const retained = new Set<Step>();
      const unchanged = (step: Step) => {
        const old = prior.plan.get(step.id);
        return old && old.signature === step.signature && old.def.local === step.def.local && old.host?.id === step.host?.id &&
          sameValue(old.values, step.values) && sameValue(old.config, step.config) && sameValue(old.entry.enclosed, step.entry.enclosed);
      };
      for (const root of this.steps) if (root.inside && root !== prior.plan.get(root.id) && unchanged(root) &&
          root.inside.length === prior.plan.get(root.id)?.inside?.length && root.inside.every(unchanged)) retained.add(root);
      for (const step of this.plan.values()) {
        const old = prior.plan.get(step.id), cache = prior.state.samples.get(step.id), preview = shown.get(step.id);
        if (!old || step.def.local !== old.def.local || step.entry.owner !== old.entry.owner) continue;
        const same = old === step || retained.has(step.host ?? step);
        if (same || !step.inside && !step.host && !old.inside && !old.host && old.signature === step.signature && old.media.reads.fits(old.values, step.values)) {
          const kept = (sample: Sample) => same ? sample : refreshed(step, sample);
          if (preview) previews.set(step.id, kept(preview));
          if (cache) state.samples.set(step.id, kept(cache));
          continue;
        }
        const empty: Sample = { value: emptyOutputs(step.outputs), previous: null };
        const ports = Object.keys(step.outputs), both = ports.filter(name => old.outputs[name]);
        const sameNode = old.def.create === step.def.create;
        const goesOn = sameNode && (both.length || !ports.length) && both.every(name => sameValue(old.outputs[name], step.outputs[name]));
        const changed = step.bindings.filter(([name]) => !sameValue(old.entry.sources[name], step.entry.sources[name])).map(([name]) => name);
        const carried = (sample: Sample): Sample => ({
          ...sample, value: portioned(step.outputs, sample.value), previous: sample.previous && { ...sample.previous, outputs: portioned(step.outputs, sample.previous.outputs) }, raw: undefined,
          reconnected: changed.length ? [...new Set([...sample.reconnected ?? [], ...changed])] : sample.reconnected,
        });
        if (preview?.inputs && old.def.create === step.def.create) {
          const inputs = Object.fromEntries(Object.entries(preview.inputs).map(([name, value]) =>
            [name, sameValue(old.shapes[name], step.shapes[name]) ? value : undefined]));
          previews.set(step.id, { ...goesOn ? carried(preview) : empty, inputs });
        }
        if (cache && goesOn) state.samples.set(step.id, carried(cache));
        else if (sameNode && step.def.plays && cache?.previous) {
          state.samples.set(step.id, { ...empty, previous: { ...cache.previous, outputs: empty.value } });
        }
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
        const members = step.inside ? [step, ...step.inside] : [step];
        if (!members.some(node => keeps(node) || beside(node, this.compiled) || node.sink || needed.has(node.id))) continue;
        steps.push(step);
        for (const node of members) for (const [, from] of node.wires) needed.add(from.node);
      }
      return steps.reverse();
    }

    visible(ids: readonly string[]) {
      const steps = this.demand(ids);
      return this.plan.size === this.steps.length ? steps : steps.flatMap(step => step.inside ? [step, ...step.inside] : [step]);
    }

    owes(steps: readonly Step[]) {
      const { samples, observed = samples } = this.state;
      return steps.filter(step => observed.get(step.id)?.late && !stays(step)).length;
    }

    *observe(state: State, strict: boolean, steps: readonly Step[], hold = false, exact = false, edit = false) {
      state.changed = undefined;
      const view = { ...state, samples: new Map(state.samples) };
      yield* runTick(steps, view, state.samples, strict, hold, exact, this.compiled ? undefined : this.plan, edit ? "edit" : "look");
      state.observed = view.samples;
      state.previews = undefined;
      return view.held?.message ?? null;
    }

    continuous(steps: readonly Step[], samples: Samples) {
      return steps.some(({ id, timeout, def }) => timeout ? timeout.waiting : !!def.local?.edited || !!samples.get(id)?.timed || !!samples.get(id)?.late || !!samples.get(id)?.passing);
    }

    turning({ samples, late }: State) {
      return this.loops.some(id => !sameValue(samples.get(id)?.value, late.get(id)));
    }

    watch(ids: readonly string[]) {
      const state = { ...this.state };
      this.observe(state, false, this.demand(ids)).next();
      return state.observed ?? state.samples;
    }

    glance(id: string) {
      return this.watch([id]).get(id);
    }

    target(seconds: number | null | undefined, mode?: Mode) {
      const { clock, held } = this.state;
      const next = clock.tick + Number(!held);
      if (!Number.isSafeInteger(next)) throw RangeError("Simulation time range exceeded");
      if (seconds == null) return next;
      if (mode === "live" || clock.elapsed)
        return clock.tick < 0 || seconds > clocks.position(clock) + 5e-10 ? next : clock.tick;
      return tickAt(seconds, this.hz, this.rate);
    }

    photograph(steps: Step[], state: State, clock: Clock, source: Source) {
      const samples = new Map(state.samples);
      const previous = this.state.clock.tick < clock.tick ? this.state.samples : undefined;
      let cut = false;
      watch.moment = clock;
      try {
        run(steps, { ...state, samples }, true, step => {
          const { id } = step, real = state.samples.get(id), { media } = this.plan.get(id)!;
          if (cut || !real || media.holds || real.files?.size || real.fault) return;
          const raw = read(step, samples, state.late);
          if (!real.timed && raw.every((value, i) => sameValue(value, real.raw?.[i]))) return;
          const calls = step.inside && { clock, read: (child: Step) => read(child, samples, state.late), samples, finish: new Map() };
          const sample = evaluate(step, raw, previous?.get(id), clock, true, { exact: true, ticking: true, calls });
          if (!sample || typeof sample === "function") return;
          if (sample.route !== real.route) cut = true;
          for (const [port, value] of Object.entries(real.value)) {
            const shot = sample.value[port];
            if (api.isPicture(value) && (!api.isPicture(shot) || shot.width !== value.width || shot.height !== value.height)) cut = true;
          }
          samples.set(id, sample);
        });
        return valueOf(source, cut ? state.samples : samples, state.late);
      } finally {
        watch.moment = state.clock;
      }
    }

    *advance(seconds: number | null | undefined, { admitted, play, requested, strict = false, limit = Infinity,
      hold = false, awake: shown = false, committed, mode, seek, document = this.plan, intake, scope }: Options = {}) {
      const exact = !hold && mode !== undefined && mode !== "live";
      const { hz } = this;
      const target = this.target(seconds, mode);
      const base = strict && target < this.state.clock.tick ? initialState(hz) : this.state;
      if (target < base.clock.tick)
        throw RangeError("Simulation time cannot move backwards. Reset before seeking.");
      const state: State = { ...base, samples: new Map(base.samples) };
      const wanted = this.steps;
      let steps = 0;
      while ((state.held || state.clock.tick < target) && steps < limit) {
        if (!state.held) {
          const { clock } = state, tick = clock.tick + 1;
          state.clock = seconds != null && (mode === "live" || clock.elapsed) ? clocks.live(clock, hz, seconds)
            : clocks.fixed(tick, hz, seconds == null ? clock : undefined,
                seek && seconds != null ? tick === target ? seconds : tick / hz : undefined, this.rate);
          if (tick === this.lastTick) state.clock = { ...state.clock, last: true };
          state.late = intake ? Object.assign(new Map(state.next), { intake }) : state.next;
        }
        yield* runTick(admitted?.size ? scheduled(this.plan, admitted) : this.steps, state, base.samples, strict, hold, exact, this.compiled ? undefined : document, undefined, admitted, scope, play);
        if ((exact || mode === "rehearsal") && api.waiting()) yield scope === undefined ? undefined : { plan: this.plan, state };
        if (state.held) {
          if (api.loading()) {
            const reading = api.reading();
            do yield scope === undefined ? undefined : { plan: this.plan, state }; while ((this.compiled || document === api.live()) && reading());
            continue;
          }
          if (exact && !this.compiled) {
            if (mode !== "exact") throw { message: state.held.message, passing: "late" };
            yield { plan: this.plan, state };
            continue;
          }
          break;
        }
        state.edited = false;
        state.next = this.heldIn(state.samples);
        tidy(this, state, true);
        steps++;
        if (committed?.(state.samples, clocks.position(state.clock)) || !this.compiled && document !== api.live()) break;
      }
      const owed = (exact || !requested && !mode) && !steps && target === state.clock.tick && wanted.some(({ id }) => state.samples.get(id)?.late);
      if (owed) {
        const due = wanted.filter(step => state.samples.get(step.id)?.late || !keeps(step) && !beside(step, this.compiled));
        yield* runTick(due, state, base.samples, strict, hold, exact, this.compiled ? undefined : this.plan);
        state.next = this.heldIn(state.samples);
      }
      if (steps || owed) state.observed = state.previews = undefined;
      const { tick } = state.clock;
      let held = state.held?.message ?? null;
      if (held === null && (state.edited || !steps && (requested || base.observed)) && tick >= 0)
        held = yield* this.observe(state, strict, wanted, hold, exact, !!state.edited && !requested);
      const active = shown || !!state.retry || tick < 0 || state.edited && this.steps.some(step => keeps(step) || beside(step, this.compiled)) ||
        this.turning(state) || this.continuous(wanted, state.observed ?? state.samples);
      const time = clocks.position(state.clock);
      const progress: Progress = {
        reached: tick === target && held === null, held, tick: tick < 0 ? null : tick,
        time, next: active ? clocks.position(state.clock, 1) : null,
        steps, ...owed && { io_changed: true },
      };
      return { state, steps: wanted, progress };
    }
  };
};
