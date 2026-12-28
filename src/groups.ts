import { heard, plainSound, Stream } from "./streams.ts";
import type radio from "./radio.ts";
import type { Broadcast } from "./radio.ts";
import type ferry from "./ferry.ts";
import type { Options, Progress } from "./simulation.ts";
import type { Clock, Given, Plan, Simulation, Source, State, Values } from "./types.ts";

type Work = ReturnType<Simulation["advance"]>;
interface Crossing { readonly reader: string; readonly stream: Stream; readonly wire: Source; readonly key: string; readonly previous?: { owner: string; key: string }; readonly id: string; readonly from: string; readonly to: string; readonly last: boolean; readonly late: boolean }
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
interface Surroundings extends Pick<Given, "clocks" | "watch">, Pick<Values, "sameValue" | "emptyOutputs"> {
  readonly ferry: ReturnType<typeof ferry>;
  radio(): ReturnType<typeof radio>;
  subscriptions(plan: Plan): string[];
  readonly Simulation: new (plan: Plan, hz: number, prior?: Simulation) => Simulation;
  waiting(id: string): boolean; live(): Simulation;
  start(sim: Simulation, time: number | null, options: Options): Pick<Tick, "work" | "done" | "again">;
  audio(group: string, clock: Clock, origin: number): boolean;
  pressing(id?: string): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { Simulation, clocks, ferry, watch, sameValue, emptyOutputs, waiting, live, start, pressing } = api;
  const wanted = new Set<string>();
  let groups = new Map<string, Group>(), marked = false, away: ReadonlySet<string> = new Set();
  let joining: number | undefined;
  const arrived = new Map<string, unknown>();
  const listeners = new Map<string, Set<string>>();
  const channels = new Map<string, Map<string, Broadcast>>();
  const here = () => groups.values().filter(({ id }) => !away.has(id));

  function install(reset = false, next = away) {
    const old = groups, before = away, { plan, state: { clock } } = live();
    if (reset) joining = undefined;
    away = next;
    const streams = new Map<string, Stream>();
    if (reset) api.radio().forget(() => true);
    else for (const group of old.values()) for (const crossing of group.imports) streams.set(crossing.key, crossing.stream);
    groups = new Map();
    marked = away.has("") || plan.values().some(step => step.entry.owner || step.wires.some(([, from]) => from.via));
    function group(id: string) {
      let own = groups.get(id);
      if (!own) {
        const prior = reset || before.has(id) !== away.has(id) ? undefined : old.get(id);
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
          const crossing = { wire, key, previous, id: previous?.key ?? JSON.stringify([wire.node, wire.port]), from: source, to: owner, reader: id, stream: streams.get(key) ?? new Stream(), last: i === via.length - 1, late };
          group(owner).imports.push(crossing);
          group(source).exports.push(crossing);
          previous = { owner, key };
        });
      }
    }
    for (const { id, tick } of old.values()) if (tick && !groups.get(id)?.tick) api.radio().finish(id);
    wanted.clear();
    const sends = new Set<string>();
    for (const owner of listeners.keys()) if (reset || !away.has(owner)) {
      listeners.delete(owner);
      ferry.forget(listen(owner));
    }
    for (const [owner, names] of channels) {
      const remote = before.has(owner) || before.has("") && !old.has(owner);
      const stays = remote ? away.has(owner) || away.has("") && !groups.has(owner) : groups.has(owner) && !away.has(owner);
      for (const [name, packet] of names) {
        if (!reset && stays && (!remote || away.has("") || plan.get(packet.node)?.entry.owner === owner)) continue;
        if (remote) api.radio().receive(owner, name, null, true, false);
        if (!reset && away.size) {
          transmit(owner, name, null);
          sends.add(channel(owner, name));
        }
        ferry.forget(channel(owner, name));
        names.delete(name);
      }
      if (!names.size) channels.delete(owner);
    }
    if (reset || !away.size) {
      arrived.clear();
      ferry.reset();
    }
    if (!away.size) return;
    for (const { imports } of groups.values()) for (const { id, from, to } of imports) {
      if (away.has(from)) wanted.add(id);
      else if (away.has(to)) sends.add(id);
    }
    for (const [owner, names] of channels) for (const name of names.keys()) sends.add(channel(owner, name));
    for (const group of here()) sends.add(listen(group.id));
    ferry.keep(sends);
    for (const id of arrived.keys()) if (!wanted.has(id)) {
      arrived.delete(id);
      ferry.forget(id);
    }
    for (const [id, value] of arrived) show(id, value);
    if (!reset) share();
  }

  function show(id: string, value: unknown) {
    const [node, port, ...more] = JSON.parse(id) as string[], { state, plan } = live(), step = plan.get(node);
    if (more.length || !step || !Object.hasOwn(step.outputs, port)) return;
    for (const samples of [state.samples, state.previews, state.observed]) {
      const last = samples?.get(node) ?? { value: emptyOutputs(step.outputs), previous: null };
      samples?.set(node, { ...last, value: Object.freeze({ ...last.value, [port]: value }) });
    }
  }

  const channel = (owner: string, name: string) => JSON.stringify(["channel", owner, name]);
  const listen = (owner: string) => JSON.stringify(["listen", owner, "channel:"]);
  const editor = new Set([""]);

  function transmit(owner: string, name: string, packet: Broadcast | null, sound = false, current = true) {
    const to = away.has("") ? editor : new Set(listeners.keys().filter(id => {
      const names = listeners.get(id)!;
      return id !== owner && (names.has(name) || names.has("channel:"));
    }));
    const id = channel(owner, name);
    if (to.size) ferry.give(id, packet, to, sound, current);
    else ferry.unsend(id);
  }

  function broadcast(group: Group, offered?: ReadonlyMap<string, Set<string>>) {
    if (!away.size) return;
    const { id, plan, clock } = group;
    if (away.has("")) ferry.give(listen(id), api.subscriptions(plan), editor, false);
    const sent = api.radio().broadcasts(id, offered), next = new Map<string, Broadcast>();
    for (const [name, { packet, offered }] of sent) {
      next.set(name, packet);
      const audio = heard(packet.value);
      if (!audio || !offered || clock.delta || !plainSound(packet.value)) transmit(id, name, packet, audio && offered);
    }
    for (const name of channels.get(id)?.keys() ?? []) if (!next.has(name)) transmit(id, name, null);
    channels.set(id, next);
  }

  function arrive(items: readonly (readonly [id: string, heard: boolean])[], data: readonly Uint8Array[]) {
    let deliveries;
    try {
      deliveries = items.map(([id, heard], i) => {
        const key = wanted.has(id) ? undefined : JSON.parse(id) as string[];
        if (key && (key.length !== 3 || !away.size)) return;
        return { id, key, heard, ...ferry.opened(data[i]) };
      });
    } catch {
      return;
    }
    for (const delivery of deliveries) {
      if (!delivery) continue;
      const { id, key, heard, value } = delivery;
      const { current, sound } = ferry.accept(id, heard, delivery);
      if (!current && !sound) continue;
      if (key) {
        const [kind, owner, name] = key;
        if (kind === "listen" && current && !away.has("") && away.has(owner) && Array.isArray(value)) {
          listeners.set(owner, new Set(value));
          for (const [from, names] of channels) for (const [name, packet] of names) transmit(from, name, packet);
        }
        if (kind !== "channel" || !(away.has(owner) || away.has("") && !groups.has(owner))) continue;
        const packet = value as Broadcast | null;
        if (packet && !away.has("") && live().plan.get(packet.node)?.entry.owner !== owner) continue;
        api.radio().receive(owner, name, packet, current, sound);
        if (current) {
          const names = channels.get(owner) ?? new Map<string, Broadcast>();
          if (packet) names.set(name, packet);
          else names.delete(name);
          channels.set(owner, names);
        }
        if (!away.has("")) transmit(owner, name, packet, sound, current);
        continue;
      }
      if (sound) for (const { imports } of here()) for (const crossing of imports) if (crossing.id === id && away.has(crossing.from)) crossing.stream.take(value);
      if (current) {
        arrived.set(id, value);
        show(id, value);
      }
    }
  }

  function carry(group: Group, state: State, clock?: Clock) {
    const loads = new Map<string, { value: unknown; offered: boolean; to: Set<string> }>();
    for (const { id, to, stream, wire, previous } of group.exports) {
      const sample = previous ? undefined : state.samples.get(wire.node), delivery = previous && group.sent.get(previous.key);
      const offered = !!clock && (previous ? !!delivery?.fresh : sample?.tick === clock.tick && !!sample.offered?.has(wire.port));
      const value = previous ? delivery?.value : sample?.value[wire.port];
      if (!away.has(to)) {
        if (offered) stream.offer(value, clock);
      } else if (delivery || sample) {
        const load = loads.get(id);
        if (load) load.to.add(to);
        else loads.set(id, { value: value ?? null, offered, to: new Set([to]) });
      }
    }
    for (const [id, { value, offered, to }] of loads) {
      if (!heard(value)) ferry.give(id, value, to, false);
      else if (offered && (clock?.delta || !plainSound(value))) ferry.give(id, value, to, true);
    }
  }

  function share() {
    for (const group of here()) {
      broadcast(group);
      if (group.clock.tick >= 0) carry(group, live().state);
    }
  }

  function incoming({ previous, wire, id, from }: Crossing) {
    if (away.has(from)) return arrived.get(id) ?? null;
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
    const offered = api.radio().finish(group.id, group.plan);
    broadcast(group, offered);
    group.sent = tick.sent;
    carry(group, state, state.clock);
    group.tick = undefined;
    tick.done();
  }

  function play(time: number | null, options: Options, drain: boolean) {
    const { state, hz } = live();
    const first = joining !== undefined || state.clock.tick < 0, at = first ? joining ?? 0 : time ?? clocks.position(state.clock, 1);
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
    for (const group of here()) {
      if (group.tick) turn(group);
      else if (marked && !drain && (time === null || joining !== undefined || group.clock.tick < 0 || moving && at + 5e-10 >= group.due)) begun.add(group);
    }
    for (const group of begun) {
      if (joining !== undefined) group.clock = state.clock;
      open(group, time === null ? null : at, options);
    }
    for (const group of begun) turn(group);
    let next = Infinity;
    let running = 0;
    for (const group of here()) {
      if (group.tick) running++;
      else if (group.active || api.radio().pending(group.id) || group.imports.some(entry => {
        const sent = group.sent.get(entry.key);
        return !sent || entry.stream.pending || !sameValue(sent.raw, incoming(entry)) || entry.late && (sent.received || sent.fresh || !sameValue(sent.value, sent.before));
      })) next = Math.min(next, group.due);
    }
    const remote = marked && away.size && !here().some(() => true);
    if (remote && moving && !drain) steps = 1;
    if (steps) {
      if (time === null && !running) state.clock = clocks.fixed(state.clock.tick + 1, hz, undefined, state.clock);
      else if (time !== null && moving) state.clock = clocks.live(state.clock, hz, at);
      joining = undefined;
      state.edited = false;
      live().state = { ...state };
    }
    if (remote) next = clocks.position(state.clock, 1);
    if (!marked && !running) groups.clear();
    const tick = joining === undefined ? state.clock.tick : -1;
    const progress: Progress = {
      tick: tick < 0 ? null : tick, time: clocks.position(state.clock), next: Number.isFinite(next) ? next : null, steps,
      held: null, reached: tick >= 0, running, io_changed: changed || !!steps, look: running ? .008 : undefined,
    };
    return progress;
  }

  return {
    clock: (owner = "") => !away.has(owner) && groups.get(owner)?.clock || live().state.clock,
    moments: () => groups.size ? Object.fromEntries(groups.values().map(({ id, clock }) => [id, clock])) : undefined,
    join(time: number) {
      joining = time;
      if (!time) return;
      const { state, hz } = live(), tick = Math.max(1, Math.round(time * hz)) - 1;
      const prior = clocks.fixed(tick, hz, undefined, undefined, time - 1 / hz);
      state.clock = { ...prior, ms: time * 1000, elapsed: { tick, time, from: time, steps: 0, lead: 0 } };
    },
    install, play, arrive, enabled: () => marked, away: (owner = "") => away.has(owner), parted: () => away.size > 0,
    renew() {
      ferry.renew();
      share();
    },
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
    held: () => groups.values().flatMap(({ sent, tick, imports }) => [...sent.values(), ...tick?.sent.values() ?? [], ...imports.map(entry => entry.stream.held)]).toArray().concat(arrived.values().toArray()),
  };
};
