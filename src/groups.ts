import { Stream } from "./streams.ts";
import type radio from "./radio.ts";
import type { Options, Progress } from "./simulation.ts";
import type { Clock, Given, Plan, Simulation, Source, State, Values } from "./types.ts";

type Work = ReturnType<Simulation["advance"]>;
interface Crossing { readonly reader: string; readonly stream: Stream; readonly wire: Source; readonly key: string; readonly previous?: { owner: string; key: string }; readonly last: boolean; readonly late: boolean }
interface Delivery { readonly value: unknown; readonly before: unknown; readonly raw: unknown; readonly fresh: boolean; readonly received: boolean }
interface Tick {
  readonly document: Plan; readonly sim: Simulation; readonly work: Work; readonly done: () => void;
  readonly dirty: Set<string>; readonly sent: Map<string, Delivery>; readonly again?: string;
  draft?: Exclude<ReturnType<Work["next"]>["value"], undefined | { progress: Progress }>;
}
interface Group {
  readonly id: string; readonly plan: Plan; readonly imports: Crossing[]; readonly exports: Crossing[];
  clock: Clock; origin: number; due: number; active: boolean; tick?: Tick;
  sent: Map<string, Delivery>;
}
interface Surroundings extends Pick<Given, "clocks" | "watch">, Pick<Values, "sameValue"> {
  radio(): ReturnType<typeof radio>;
  readonly Simulation: new (plan: Plan, hz: number, prior?: Simulation) => Simulation;
  waiting(id: string): boolean; live(): Simulation;
  start(sim: Simulation, time: number | null, options: Options): Pick<Tick, "work" | "done" | "again">;
  audio(group: string, clock: Clock, origin: number): boolean;
  pressing(id?: string): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { Simulation, clocks, watch, sameValue, waiting, live, start, pressing } = api;
  let groups = new Map<string, Group>(), marked = false;

  function install(reset = false) {
    const old = groups, { plan, state: { clock } } = live();
    const streams = new Map<string, Stream>();
    if (reset) api.radio().forget(() => true);
    else for (const group of old.values()) for (const crossing of group.imports) streams.set(crossing.key, crossing.stream);
    groups = new Map();
    marked = plan.values().some(step => step.entry.owner || step.wires.some(([, from]) => from.via));
    function group(id: string) {
      let own = groups.get(id);
      if (!own) {
        const prior = reset ? undefined : old.get(id);
        groups.set(id, own = {
          id, plan: new Map(), imports: [], exports: [], tick: prior?.tick, clock: prior?.clock ?? clock,
          origin: prior?.origin ?? 0, due: prior?.due ?? clocks.position(clock, 1), active: true, sent: prior?.sent ?? new Map(),
        });
      }
      return own;
    }
    if (marked || !reset && old.get("")?.tick) for (const [id, step] of plan) {
      group(step.entry.owner ?? "").plan.set(id, step);
      for (const [input, wire] of step.wires) {
        let previous: Crossing["previous"];
        wire.via?.forEach(([owner, late], i, via) => {
          const source = previous?.owner ?? plan.get(wire.node)?.entry.owner ?? "";
          const key = JSON.stringify([id, input, wire.node, wire.port, source, via.slice(0, i + 1)]);
          const crossing = { wire, key, previous, reader: id, stream: streams.get(key) ?? new Stream(), last: i === via.length - 1, late };
          group(owner).imports.push(crossing);
          group(source).exports.push(crossing);
          previous = { owner, key };
        });
      }
    }
    for (const { id, tick } of old.values()) if (tick && !groups.get(id)?.tick) api.radio().finish(id);
  }

  function incoming({ previous, wire }: Crossing) {
    if (previous === undefined) return live().state.samples.get(wire.node)?.value[wire.port] ?? null;
    return groups.get(previous.owner)?.sent.get(previous.key)?.value ?? null;
  }

  function open(group: Group, time: number | null, options: Options) {
    const whole = live(), { plan, clock, id, imports } = group;
    const sim = new Simulation(plan, whole.hz, whole);
    sim.state.clock = clock;
    sim.state.edited = whole.state.edited;
    const at = time === null ? null : Math.max(0, time - group.origin);
    const next = at === null ? clocks.fixed(clock.tick + 1, whole.hz, undefined, clock) : clocks.live(clock, whole.hz, at);
    const retry = api.radio().begin(id, next, plan);
    const intake = new Map<Source, unknown>(), sent = new Map<string, Delivery>();
    for (const crossing of imports) {
      const { wire, key, last, late, stream, reader } = crossing;
      const raw = incoming(crossing), received = stream.ready, prior = group.sent.get(key);
      const before = stream.read(raw, clocks, next), value = late ? prior?.before ?? null : before;
      const fresh = late ? !!prior?.received : received;
      sent.set(key, { value, before, raw, received, fresh });
      if (last) {
        intake.set(wire, value);
        if (fresh || prior?.fresh) retry.add(reader);
      }
    }
    if (retry.size) sim.state.retry = retry.union(new Set(sim.state.retry));
    const work = start(sim, at, { ...options, scope: id, document: whole.plan, intake });
    group.tick = { ...work, dirty: new Set(), document: whole.plan, sim, sent };
  }

  function publish(group: Group, tick: Tick, state: State, time: number, progress: Progress) {
    const whole = live();
    tick.sim.state = state;
    if (tick.document !== whole.plan) state = new Simulation(group.plan, whole.hz, tick.sim).state;
    const visible = whole.state;
    const retry = new Set(visible.retry);
    const late = new Map(visible.late), next = new Map(visible.next);
    for (const id of group.plan.keys()) {
      const sample = state.samples.get(id);
      if (sample) visible.samples.set(id, tick.dirty.has(id) ? { ...sample, raw: undefined, timed: 1 } : sample);
      if (state.retry?.has(id)) retry.add(id); else retry.delete(id);
      if (state.late.has(id)) late.set(id, state.late.get(id));
      if (state.next.has(id)) next.set(id, state.next.get(id));
    }
    Object.assign(visible, { late, next, retry: retry.size ? retry : undefined, observed: undefined, previews: undefined });
    if (!state.clock.tick) group.origin = time;
    group.clock = state.clock;
    group.due = group.origin + clocks.position(state.clock, 1);
    group.active = api.audio(group.id, state.clock, group.origin) || progress.next !== null || tick.dirty.size > 0 || tick.document !== whole.plan;
    api.radio().finish(group.id, group.plan);
    group.sent = tick.sent;
    for (const { stream, wire, previous } of group.exports) {
      if (previous) {
        const delivery = group.sent.get(previous.key);
        if (delivery?.fresh) stream.offer(delivery.value, state.clock);
      } else {
        const sample = state.samples.get(wire.node);
        if (sample?.tick === state.clock.tick && sample.offered?.has(wire.port)) stream.offer(sample.value[wire.port], state.clock);
      }
    }
    group.tick = undefined;
    tick.done();
  }

  function play(time: number | null, options: Options, drain: boolean) {
    const { state, hz } = live();
    const first = state.clock.tick < 0, at = first ? 0 : time ?? clocks.position(state.clock, 1);
    const moving = first || at > clocks.position(state.clock) + 5e-10;
    let steps = 0, changed = false;
    const begun = new Set<Group>();
    function turn(group: Group) {
      const tick = group.tick!;
      if (waiting(group.id)) return;
      pressing(tick.again);
      watch.moment = tick.draft?.state.clock;
      const result = api.radio().within(group.id, () => tick.work.next());
      pressing();
      if (result.done) {
        const { state, progress } = result.value;
        publish(group, tick, state, at, progress);
        steps = Math.max(steps, progress.steps);
        changed ||= !!progress.io_changed;
      } else tick.draft = result.value || undefined;
    }
    for (const group of groups.values()) {
      if (group.tick) turn(group);
      else if (marked && !drain && (time === null || group.clock.tick < 0 || moving && at + 5e-10 >= group.due)) begun.add(group);
    }
    for (const group of begun) open(group, time === null ? null : at, options);
    for (const group of begun) turn(group);
    let next = Infinity;
    let running = 0;
    for (const group of groups.values()) {
      if (group.tick) running++;
      else if (group.active || api.radio().pending(group.id) || group.imports.some(entry => {
        const sent = group.sent.get(entry.key);
        return !sent || entry.stream.pending || !sameValue(sent.raw, incoming(entry)) || entry.late && (sent.received || sent.fresh || !sameValue(sent.value, sent.before));
      })) next = Math.min(next, group.due);
    }
    if (steps) {
      if (time === null && !running) state.clock = clocks.fixed(state.clock.tick + 1, hz, undefined, state.clock);
      else if (time !== null && moving) state.clock = clocks.live(state.clock, hz, at);
      state.edited = false;
      live().state = { ...state };
    }
    if (!marked && !running) groups.clear();
    const { tick } = state.clock;
    const progress: Progress = {
      tick: tick < 0 ? null : tick, time: clocks.position(state.clock), next: Number.isFinite(next) ? next : null, steps,
      held: null, reached: tick >= 0, running, io_changed: changed || !!steps, look: running ? .008 : undefined,
    };
    return progress;
  }

  return {
    clock: (owner: string | undefined) => groups.get(owner ?? "")?.clock ?? live().state.clock,
    moments: () => groups.size ? Object.fromEntries(groups.values().map(({ id, clock }) => [id, clock])) : undefined,
    install, play, enabled: () => marked,
    wake(id: string) {
      const group = groups.get(live().plan.get(id)?.entry.owner ?? "");
      if (group) {
        group.active = true;
        group.tick?.dirty.add(id);
      }
    },
    pending: () => groups.values().some(group => !!group.tick),
    drafts: () => groups.values().flatMap(({ tick }) => tick?.draft ? [tick.draft] : []),
    fault: (id: string) => groups.values().flatMap(group => group.imports).find(entry => entry.reader === id && entry.stream.fault)?.stream.fault,
    held: () => groups.values().flatMap(({ sent, tick, imports }) => [...sent.values(), ...tick?.sent.values() ?? [], ...imports.map(entry => entry.stream.held)]),
  };
};
