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
  announce(id: string): void;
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
  const delayed = new Map<string, { owner: string; name?: string; bytes: number; frames: { at: number; value: unknown; bytes: number }[] }>();
  const waitingForSound = new Set<string>();
  const presented = new Map<string, number>();
  const delays = new Map<string, number>();
  let reported = "", measured = -Infinity;
  const listeners = new Map<string, Set<string>>();
  const subscriptions = new Map<string, string[]>();
  const channels = new Map<string, Map<string, Broadcast>>();
  const here = () => groups.values().filter(({ id }) => !away.has(id));

  function install(reset = false, next = away) {
    const old = groups, before = away, { plan, state: { clock } } = live();
    if (reset) joining = undefined;
    away = next;
    if (reset) delayed.clear();
    delays.clear();
    presented.clear();
    waitingForSound.clear();
    measured = -Infinity;
    const streams = new Map<string, Stream>();
    if (reset) api.radio().forget(() => true);
    else for (const group of old.values()) for (const crossing of group.imports) {
      if (before.has(crossing.from) === away.has(crossing.from) && before.has(crossing.to) === away.has(crossing.to)) streams.set(crossing.key, crossing.stream);
    }
    groups = new Map();
    marked = away.size > 0 || plan.values().some(step => step.entry.owner || step.wires.some(([, from]) => from.via));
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
        let path = wire.via;
        if (away.size && path?.length === 2 && !path[0][0] && !path[0][1]) {
          const from = plan.get(wire.node)?.entry.owner, to = path[1][0];
          if (from && to && from !== to) path = path.slice(1);
        }
        path?.forEach(([owner, late], i, via) => {
          const source = previous?.owner ?? plan.get(wire.node)?.entry.owner ?? "";
          const key = JSON.stringify([id, input, wire.node, wire.port, source, via.slice(0, i + 1)]);
          const crossing = { wire, key, previous, id: previous?.key ?? JSON.stringify([wire.node, wire.port]), from: source, to: owner, reader: id, stream: streams.get(key) ?? new Stream(() => api.announce(id)), last: i === via.length - 1, late };
          group(owner).imports.push(crossing);
          group(source).exports.push(crossing);
          previous = { owner, key };
        });
      }
    }
    for (const { id, tick } of old.values()) if (tick && !groups.get(id)?.tick) api.radio().finish(id);
    wanted.clear();
    subscriptions.clear();
    const sends = new Set<string>();
    for (const owner of listeners.keys()) if (reset || !remote(owner)) {
      listeners.delete(owner);
      ferry.forget(listen(owner));
    }
    for (const [owner, names] of channels) {
      const wasRemote = before.has(owner) || before.has("") && !old.has(owner);
      const stays = wasRemote ? remote(owner) : groups.has(owner) && !away.has(owner);
      for (const [name, packet] of names) {
        if (!reset && stays && (!wasRemote || !plan.has(packet.node) || (plan.get(packet.node)?.entry.owner ?? "") === owner)) continue;
        if (wasRemote) api.radio().receive(owner, name, null, true, false);
        if (!reset && away.size && (!wasRemote || !away.has(""))) {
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
    if (!away.size) {
      delayed.clear();
      return;
    }
    for (const { imports } of here()) for (const { from, wire } of imports) {
      if (away.has(from) && plan.get(wire.node)?.outputs?.[wire.port]?.type === "sound") waitingForSound.add(from);
    }
    for (const { imports } of groups.values()) for (const { id, from, to } of imports) {
      if (away.has(from)) wanted.add(id);
      else if (away.has(to)) sends.add(id);
    }
    for (const [owner, names] of channels) for (const name of names.keys()) sends.add(channel(owner, name));
    for (const group of here()) sends.add(listen(group.id));
    for (const [id, { owner, name }] of delayed) if (name ? !remote(owner) : !wanted.has(id)) delayed.delete(id);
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
    api.announce(node);
    for (const samples of [state.samples, state.previews, state.observed]) {
      const last = samples?.get(node) ?? { value: emptyOutputs(step.outputs), previous: null };
      samples?.set(node, { ...last, value: Object.freeze({ ...last.value, [port]: value }) });
    }
  }

  const channel = (owner: string, name: string) => JSON.stringify(["channel", owner, name]);
  const listen = (owner: string) => JSON.stringify(["listen", owner, "channel:"]);
  const editor = new Set([""]);
  const remote = (owner: string) => away.has(owner) || away.has("") && !groups.has(owner);

  function listening() {
    const names = new Set(here().flatMap(({ plan }) => api.subscriptions(plan)));
    return (name: string) => names.has(name) || names.has("channel:");
  }

  function transmit(owner: string, name: string, packet: Broadcast | null, sound = false) {
    const to = new Set(listeners.keys().filter(id => {
      const names = listeners.get(id)!;
      return id !== owner && (names.has(name) || names.has("channel:"));
    }));
    const id = channel(owner, name);
    const group = groups.get(owner);
    if (to.size) ferry.give(id, packet, to, sound, owner, group && group.clock.ms + group.origin * 1000);
    else ferry.unsend(id);
  }

  function broadcast(group: Group, offered?: ReadonlyMap<string, Set<string>>) {
    if (!away.size) return;
    const { id, plan, clock } = group;
    const reads = api.subscriptions(plan);
    if (!sameValue(reads, subscriptions.get(id))) {
      subscriptions.set(id, reads);
      const wants = listening();
      for (const [from, names] of channels) if (remote(from)) {
        for (const name of names.keys()) if (!wants(name)) {
          api.radio().receive(from, name, null, true, false);
          ferry.forget(channel(from, name));
          names.delete(name);
        }
        if (!names.size) channels.delete(from);
      }
    }
    ferry.give(listen(id), reads, editor, false, id);
    const sent = api.radio().broadcasts(id, offered), next = new Map<string, Broadcast>();
    for (const [name, { packet, offered }] of sent) {
      next.set(name, packet);
      const audio = heard(packet.value);
      if (!audio || !offered || clock.delta || !plainSound(packet.value)) transmit(id, name, packet, audio && offered);
    }
    for (const name of channels.get(id)?.keys() ?? []) if (!next.has(name)) transmit(id, name, null);
    channels.set(id, next);
  }

  function withdraw(owners: readonly string[]) {
    live().state.changed = undefined;
    for (const [id, { owner }] of delayed) if (owners.includes(owner)) delayed.delete(id);
    for (const owner of owners) {
      listeners.delete(owner);
      ferry.forget(listen(owner));
      for (const name of channels.get(owner)?.keys() ?? []) {
        api.radio().receive(owner, name, null, true, false);
        ferry.forget(channel(owner, name));
      }
      channels.delete(owner);
    }
  }

  function defer(id: string, owner: string, value: unknown, bytes: number, at?: number, name?: string) {
    if (at === undefined || !waitingForSound.has(owner) && !presented.has(owner) && !delayed.has(id)) return false;
    const queue = delayed.get(id) ?? { owner, name, frames: [], bytes: 0 };
    const { frames } = queue;
    frames.push({ at, value, bytes });
    queue.bytes += bytes;
    while (frames.length > 128 || frames.length > 1 && queue.bytes > 16 << 20) {
      let drop = 0;
      if (frames.length > 2 && frames[1].at > (presented.get(owner) ?? -Infinity)) {
        drop = 1;
        for (let i = 2; i + 1 < frames.length; i++) {
          if (frames[i + 1].at - frames[i - 1].at < frames[drop + 1].at - frames[drop - 1].at) drop = i;
        }
      }
      queue.bytes -= frames.splice(drop, 1)[0].bytes;
    }
    delayed.set(id, queue);
    return true;
  }

  function measure(from: string, to: string, stream: Stream) {
    if (!remote(from) || stream.presented === undefined) return;
    waitingForSound.delete(from);
    presented.set(from, Math.min(presented.get(from) ?? Infinity, stream.presented));
    if (stream.delay) for (const id of [from, to]) delays.set(id, Math.max(delays.get(id) ?? 0, stream.delay));
  }

  function arrive(items: readonly (readonly [id: string, heard: boolean, generation: number, order: number])[], data: readonly Uint8Array[]) {
    let wants: ReturnType<typeof listening> | undefined;
    const deliveries = items.map(([id, heard, generation, order], i) => {
      try {
        const key = wanted.has(id) ? undefined : JSON.parse(id) as string[];
        if (key && (key.length !== 3 || !away.size)) return;
        const delivery = ferry.opened(data[i]);
        if (key?.[0] === "channel" && delivery.value !== null && !(wants ??= listening())(key[2])) return;
        return { id, key, heard, generation, order, bytes: data[i].byteLength, ...delivery };
      } catch {
        return;
      }
    });
    for (const delivery of deliveries) {
      if (!delivery) continue;
      const { id, key, heard, value } = delivery;
      const { current, sound } = ferry.accept(id, heard, delivery);
      if (!current && !sound) continue;
      if (key) {
        const [kind, owner, name] = key;
        if (kind === "listen" && current && remote(owner) && Array.isArray(value)) {
          listeners.set(owner, new Set(value));
          for (const [from, names] of channels) if (!remote(from)) for (const [name, packet] of names) transmit(from, name, packet);
        }
        if (kind !== "channel" || !remote(owner)) continue;
        const packet = value as Broadcast | null;
        if (packet && live().plan.has(packet.node) && (live().plan.get(packet.node)?.entry.owner ?? "") !== owner) continue;
        if (current && !heard && packet && defer(id, owner, packet, delivery.bytes, delivery.at, name)) continue;
        if (current) delayed.delete(id);
        api.radio().receive(owner, name, packet, current, sound, delivery.at);
        if (current) {
          const names = channels.get(owner) ?? new Map<string, Broadcast>();
          if (packet) names.set(name, packet);
          else {
            names.delete(name);
            ferry.forget(id);
          }
          if (names.size) channels.set(owner, names);
          else channels.delete(owner);
        }
        continue;
      }
      let owner: string | undefined;
      for (const { imports } of here()) for (const crossing of imports) if (crossing.id === id && away.has(crossing.from)) {
        owner = crossing.from;
        if (sound) {
          crossing.stream.take(value, delivery.at);
          measure(owner, crossing.to, crossing.stream);
        }
      }
      if (current) {
        if (!heard && owner !== undefined && defer(id, owner, value, delivery.bytes, delivery.at)) continue;
        delayed.delete(id);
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
        else loads.set(id, { value, offered, to: new Set([to]) });
      }
    }
    for (const [id, { value, offered, to }] of loads) {
      const at = group.clock.ms + group.origin * 1000;
      if (!heard(value)) ferry.give(id, value, to, false, group.id, at);
      else if (offered && (clock?.delta || !plainSound(value))) ferry.give(id, value, to, true, group.id, at);
    }
  }

  function share() {
    for (const group of here()) {
      broadcast(group);
      if (group.clock.tick >= 0) carry(group, live().state);
    }
  }

  function incoming({ previous, wire, id, from }: Crossing) {
    if (away.has(from)) return arrived.get(id);
    if (previous === undefined) return live().state.samples.get(wire.node)?.value[wire.port];
    return groups.get(previous.owner)?.sent.get(previous.key)?.value;
  }

  function open(group: Group, time: number | null, options: Options) {
    const whole = live(), { plan, clock, id, imports } = group;
    const sim = new Simulation(plan, whole.hz, whole);
    sim.state.clock = clock;
    sim.state.edited = whole.state.edited;
    const at = time === null ? null : Math.max(0, time - group.origin);
    const next = at === null ? clocks.fixed(clock.tick + 1, whole.hz, clock) : clocks.live(clock, whole.hz, at);
    const now = time === null ? next.ms : time * 1000;
    const retry = api.radio().begin(id, next, plan, now);
    const intake = new Map<Source, unknown>(), sent = new Map<string, Delivery>();
    function read(crossing: Crossing) {
      const { wire, key, last, late, stream, reader } = crossing;
      const raw = incoming(crossing), received = stream.ready, prior = group.sent.get(key);
      const before = stream.read(raw, clocks, next, now), value = late ? prior?.before : before;
      const fresh = late ? !!prior?.received : received;
      sent.set(key, { value, before, raw, received, fresh });
      if (last) {
        intake.set(wire, value);
        if (fresh || prior?.fresh) retry.add(reader);
      }
    }
    if (delayed.size) {
      for (const crossing of imports) if (crossing.stream.presented !== undefined) read(crossing);
      advance(now);
    }
    for (const crossing of imports) if (!sent.has(crossing.key)) read(crossing);
    if (retry.size) sim.state.retry = retry.union(new Set(sim.state.retry));
    if (at !== null && at <= clocks.position(clock) + 5e-10 && clock.tick >= 0) {
      sim.state.edited = true;
      sim.state.late = Object.assign(new Map(sim.state.late), { intake });
    }
    const work = start(sim, at, { ...options, scope: id, document: whole.plan, intake });
    group.tick = { ...work, dirty: new Set(), document: whole.plan, sim, sent };
  }

  function publish(group: Group, tick: Tick, state: State, time: number, progress: Progress) {
    const whole = live();
    if (!progress.steps && state.observed) state = { ...state, samples: state.observed };
    tick.sim.state = state;
    if (tick.document !== whole.plan) state = new Simulation(group.plan, whole.hz, tick.sim).state;
    const visible = whole.state;
    const retry = new Set(visible.retry);
    const late = new Map(visible.late), next = new Map(visible.next);
    for (const id of group.plan.keys()) {
      const sample = state.samples.get(id);
      if (sample && (sample !== visible.samples.get(id) || tick.dirty.has(id))) {
        visible.changed?.add(id);
        visible.samples.set(id, tick.dirty.has(id) ? { ...sample, raw: undefined, timed: 1 } : sample);
      }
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

  function advance(now: number) {
    delays.clear();
    presented.clear();
    for (const { imports } of here()) for (const { stream, from, to } of imports) {
      measure(from, to, stream);
    }
    api.radio().delays(measure);
    for (const [id, queue] of delayed) {
      const { owner, frames, name } = queue;
      if (waitingForSound.has(owner)) {
        if (now - frames[0].at < 500) continue;
        waitingForSound.delete(owner);
      }
      const until = presented.get(owner) ?? now;
      let ready = 0;
      while (ready < frames.length && frames[ready].at <= until + 1e-6) ready++;
      if (!ready) continue;
      const { value } = frames[ready - 1];
      if (name) {
        const packet = value as Broadcast;
        api.radio().receive(owner, name, packet, true, false);
        const names = channels.get(owner) ?? new Map<string, Broadcast>();
        channels.set(owner, names.set(name, packet));
      } else {
        arrived.set(id, value);
        show(id, value);
      }
      for (const frame of frames.splice(0, ready)) queue.bytes -= frame.bytes;
      if (!frames.length) delayed.delete(id);
    }
  }

  function play(time: number | null, options: Options, drain: boolean) {
    const { state, hz } = live();
    const first = joining !== undefined || state.clock.tick < 0, at = first ? joining ?? 0 : time ?? clocks.position(state.clock, 1);
    const moving = first || at > clocks.position(state.clock) + 5e-10;
    if (away.size) advance(at * 1000);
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
      else if (marked && !drain) {
        const refresh = !moving && away.size && (state.edited || group.imports.some(entry => away.has(entry.from) && !sameValue(group.sent.get(entry.key)?.raw, incoming(entry))));
        if (time === null || joining !== undefined || group.clock.tick < 0 || moving && at + 5e-10 >= group.due || refresh) begun.add(group);
      }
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
    if (!moving && begun.size) {
      state.edited = false;
      changed = true;
    }
    if (steps) {
      if (time === null && !running) state.clock = clocks.fixed(state.clock.tick + 1, hz, state.clock);
      else if (time !== null && moving) state.clock = clocks.live(state.clock, hz, at);
      joining = undefined;
      state.edited = false;
      live().state = { ...state };
    }
    if (remote) next = clocks.position(state.clock, 1);
    if (delayed.size) next = Math.min(next, at + 1 / hz);
    if (!marked && !running) groups.clear();
    const tick = joining === undefined ? state.clock.tick : -1;
    const progress: Progress = {
      tick: tick < 0 ? null : tick, time: clocks.position(state.clock), next: Number.isFinite(next) ? next : null, steps,
      held: null, reached: tick >= 0, running, io_changed: changed || !!steps, look: running ? .008 : undefined,
    };
    return progress;
  }

  function capture(time: number) {
    const age = (owner: string) => {
      const group = groups.get(owner);
      if (!group || group.clock.tick < 0 || away.has(owner)) return;
      const older = time - group.origin * 1000 - group.clock.ms;
      return older >= .5 ? older : undefined;
    };
    const crossings = new Map<Source, Map<string, { value: unknown; age?: number; held: boolean; remote?: boolean }>>();
    for (const group of here()) for (const crossing of group.imports) {
      const sent = group.sent.get(crossing.key);
      if (!sent) continue;
      let path = crossings.get(crossing.wire);
      if (!path) crossings.set(crossing.wire, path = new Map());
      if (crossing.previous && away.has(crossing.from)) {
        path.set(crossing.from, { value: arrived.get(crossing.id), held: false, remote: true });
      }
      path.set(group.id, { value: sent.value, age: age(group.id), held: !crossing.late && !sameValue(sent.value, incoming(crossing)) });
    }
    return {
      age, crossings,
      received: (node: string, port: string) => arrived.get(JSON.stringify([node, port])),
      transmission: (owner: string, id: string) => channels.get(owner)?.values().find(packet => packet.node === id)?.value,
    };
  }

  return {
    capture,
    soundDelays() {
      if (!delays.size && !reported) return;
      const now = clocks.wall();
      if (now - measured < 500) return;
      measured = now;
      const current = Object.fromEntries(delays.entries().map(([id, ms]) => [id, Math.round(ms)]));
      const next = delays.size ? JSON.stringify(current) : "";
      if (reported === next) return;
      reported = next;
      return current;
    },
    clock: (owner = "") => !away.has(owner) && groups.get(owner)?.clock || live().state.clock,
    moments: () => groups.size ? Object.fromEntries(here().map(({ id, clock }) => [id, clock])) : undefined,
    join(time: number) {
      live().state.changed = undefined;
      joining = marked ? time : undefined;
      if (!time) return;
      const { state, hz } = live(), tick = Math.max(1, Math.round(time * hz)) - 1;
      const prior = clocks.fixed(tick, hz, undefined, time - 1 / hz);
      state.clock = { ...prior, ms: time * 1000, elapsed: { tick, time, from: time, steps: 0, lead: 0 } };
    },
    borders() {
      const cables = groups.values().flatMap(group => group.imports.map(({ id, from, to }) => [id, from, to])).toArray();
      const listens = Object.fromEntries(here().map(group => [group.id, api.subscriptions(group.plan)]));
      return { cables, listens };
    },
    install, play, arrive, withdraw, enabled: () => marked, away: (owner = "") => away.has(owner), parted: () => away.size > 0,
    renew() {
      live().state.changed = undefined;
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
    fault: (id: string) => groups.values().flatMap(group => group.imports).find(entry => entry.reader === id && entry.stream.fault)?.stream.fault
      ?? groups.values().flatMap(group => group.exports).filter(entry => entry.wire.node === id).map(entry => ferry.fault(entry.id)).find(Boolean),
    held: () => groups.values().flatMap(({ sent, tick, imports }) => [...sent.values(), ...tick?.sent.values() ?? [], ...imports.map(entry => entry.stream.held)]).toArray().concat(arrived.values().toArray(), delayed.values().map(queue => queue.frames).toArray()),
  };
};
