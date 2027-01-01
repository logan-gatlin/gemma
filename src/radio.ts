import { any, array, boolean, number, string, struct, unescapeName } from "../libraries/core/internal.ts";
import { plainSound, Stream } from "./streams.ts";
import type { Kind } from "../libraries/core/index.ts";
import type { Active, Clock, Errand, Given, Plan, Spot, Step, Values } from "./types.ts";

export interface Broadcast { readonly node: string; readonly since: number; readonly value: unknown }
interface Voice { readonly owner: string; readonly since: number; readonly spot: Spot; readonly start: number; readonly value: unknown; readonly stamp: string }
type Band = Map<string, ReadonlyMap<string, Voice>>;
type Reads = ReadonlyMap<string, ReadonlyMap<string, string>>;
type Senders = Map<string, Map<number, number>>;
interface Group { readonly nodes: number[]; waits: number; weakest: number }
type Run = Errand;
type Surroundings = Pick<Values, "sameValue" | "snapshot" | "valueShape"> & Pick<Given, "watch" | "using" | "clocks"> & { plan(): Plan; changed(id: string): void };

export default (api: Surroundings) => {
  "use strict";
  const { watch, sameValue, snapshot, valueShape } = api;
  const prefix = "channel:", is = (key: string) => key.startsWith(prefix);
  const live: Band = new Map(), released = new Map<string, { id: string; fault?: string }>();
  const readers = new Set<string>(), writers = new Set<string>();
  let serial = 0, tick: number | undefined, past: Band = new Map();
  const latest = new Map<string, Map<string, number>>(), writing = new Map<string, Map<string, number>>();
  let turn = 1;
  const starts = new WeakMap<object, number>();
  interface Call { readonly key: string; readonly sent: Map<string, { voice?: Voice; offered: boolean }> }
  const calls = new WeakMap<Active, Call>();
  let before = new Map<Step, string[]>();
  let schedule: ReturnType<typeof prepare> | undefined;
  let arranged: readonly Step[] | undefined, order: readonly Step[] = [];
  let staged: { readonly by: object; readonly band: Band } | undefined;
  let sent = new Map<string, Voice>();
  let announced = new Map<string, readonly [id: string, kind: Kind]>();

  interface Air {
    readonly id: string; readonly clock: Clock; readonly members: ReadonlyMap<string, Step>;
    readonly intake: Band; readonly current: Band; left?: Set<string>;
    readonly received: Map<string, unknown>; readonly offered: Map<string, Set<string>>;
    sounds?: WeakMap<Voice, Clock>;
  }
  interface Reader { readonly id: string; readonly spot: Spot; readonly name: string; readonly stream: Stream }
  const lanes = new Map<string, Air>(), streams = new Map<string, Reader>();
  let local: Air | undefined;
  const published = (key: string) => is(key) || key.startsWith("page:");
  const tableFor = (name: string) => local && published(name) ? local.current : live;

  function begin(id: string, clock: Clock, members: ReadonlyMap<string, Step>, now?: number) {
    const intake = new Map(live.entries().filter(([key]) => published(key)));
    const retry = new Set<string>(), received = new Map<string, unknown>();
    for (const [key, reader] of streams) if (reader.id === id) {
      const { name, spot, stream } = reader, voice = top(intake.get(name));
      if (!members.has(spot[0]) || voice && members.has(voice.spot[0]) && !stream.pending) {
        streams.delete(key);
        continue;
      }
      if (stream.pending) retry.add(spot[0]);
      received.set(key, stream.read(voice?.value ?? null, api.clocks, clock, now));
    }
    lanes.set(id, { id, clock, members, intake, current: new Map(intake), received, offered: new Map() });
    return retry;
  }

  function within<T>(id: string | undefined, visit: () => T) {
    const prior = local;
    local = id === undefined ? undefined : lanes.get(id);
    try { return visit(); } finally { local = prior; }
  }

  function finish(id: string, members?: ReadonlyMap<string, Step>) {
    const air = lanes.get(id);
    lanes.delete(id);
    if (!air || !members) return;
    const owns = ([node]: Spot) => members.has(node) && !air.left?.has(node);
    for (const name of new Set([...air.intake.keys(), ...air.current.keys()])) {
      const before = air.intake.get(name), after = air.current.get(name);
      if (before === after) continue;
      const voices = new Map(live.get(name));
      for (const [key, voice] of before ?? []) if (owns(voice.spot) && !after?.has(key)) voices.delete(key);
      for (const [key, voice] of after ?? []) if (owns(voice.spot) && voice !== before?.get(key)) voices.set(key, voice);
      if (voices.size) live.set(name, voices);
      else live.delete(name);
    }
    for (const [name, senders] of air.offered) {
      const voice = top(live.get(name));
      if (!voice || !owns(voice.spot) || !senders.has(JSON.stringify(voice.spot))) continue;
      if (plainSound(voice.value)) for (const other of lanes.values()) (other.sounds ??= new WeakMap()).set(voice, air.clock);
      for (const reader of streams.values()) if (reader.id !== id && reader.name === name) reader.stream.offer(voice.value, air.clock);
    }
    return air.offered;
  }

  function subscriptions(plan: Plan, reads: Reads) {
    const names = new Set<string>();
    for (const { id, args, entry } of plan.values()) {
      for (const name of reads.get(id)?.keys() ?? []) if (is(name)) names.add(name);
      for (const [key, sends] of Object.entries(entry.interface.channels ?? {})) {
        const name = args?.[key];
        if (!sends && typeof name === "string" && is(name)) names.add(unescapeName(name));
      }
    }
    return [...names];
  }

  function broadcasts(owner: string, offered?: ReadonlyMap<string, Set<string>>) {
    const sent = new Map<string, { packet: Broadcast; offered: boolean }>();
    for (const [name, voices] of live) if (is(name)) {
      let best: Voice | undefined;
      for (const voice of voices.values()) if (voice.owner === owner && (!best || voice.start >= best.start)) best = voice;
      if (!best) continue;
      const { spot, value, since } = best;
      sent.set(name, { packet: { node: spot[0], since, value }, offered: !!offered?.get(name)?.has(JSON.stringify(spot)) });
    }
    return sent;
  }

  function receive(owner: string, name: string, packet: Broadcast | null, current: boolean, sound: boolean, at?: number) {
    const key = "remote:" + owner, voices = new Map(live.get(name));
    if (packet) {
      const { node, value, since } = packet, previous = voices.get(key);
      if (!previous || previous.since !== since || previous.spot[0] !== node || !sameValue(previous.value, value)) {
        voices.set(key, { owner, since, spot: [node], start: 0, value, stamp: JSON.stringify([++serial, node]) });
      }
      if (sound && top(voices) === voices.get(key)) {
        for (const reader of streams.values()) if (reader.name === name) reader.stream.take(value, at);
      }
    } else voices.delete(key);
    if (current) {
      if (voices.size) live.set(name, voices);
      else live.delete(name);
    }
  }

  function merge(destination: Band, changes: Band, film = false) {
    for (const [name, voices] of changes) {
      const table = destination === live ? tableFor(name) : destination;
      if (voices.size) table.set(name, voices);
      else {
        const former = film && is(name) && top(table.get(name));
        if (former && !released.get(name)?.fault) released.set(name, { id: former.spot[0] });
        table.delete(name);
      }
    }
    return destination;
  }

  function changes(write = false) {
    const draft = watch.node?.draft, acts = draft?.notes;
    if (!acts || !write && staged?.by !== acts) return;
    if (staged?.by !== acts) {
      const band: Band = new Map();
      staged = { by: acts, band };
      acts.push(() => {
        if (staged?.by === acts) staged = undefined;
        merge(live, band, !!draft?.film);
      });
    }
    return staged.band;
  }

  function voicesFor(name: string, call?: Call) {
    const voices = tableFor(name).get(name), change = call?.sent.get(name);
    if (!call || !change) return voices;
    const next = new Map(voices);
    if (change.voice) next.set(call.key, change.voice);
    else next.delete(call.key);
    return next;
  }

  const proposals = (call: Call): Band => new Map(call.sent.keys().map(name => [name, voicesFor(name, call)!]));

  function band(item?: Active) {
    const call = item && calls.get(item), ahead = call ? proposals(call) : item ? undefined : changes();
    const base = local ? merge(new Map(live.entries().filter(([key]) => !published(key))), local.current) : live;
    return ahead ? merge(new Map(base), ahead) : base;
  }

  function top(voices?: ReadonlyMap<string, Voice>) {
    let last: Voice | undefined;
    if (voices) for (const voice of voices.values()) {
      if (!last || (voice.owner === last.owner ? voice.start >= last.start :
        voice.since > last.since || voice.since === last.since && voice.owner > last.owner)) last = voice;
    }
    return last;
  }

  const winner = (name: string, item?: Active) => top(item ? voicesFor(name, calls.get(item)) : changes()?.get(name) ?? tableFor(name).get(name));

  function channels(item?: Active) {
    const from = band(item), names = [...from.keys()].filter(is).sort();
    const value = Object.freeze(names.map(name => name.slice(prefix.length)));
    const senders = names.map(name => top(from.get(name))!.spot[0]);
    return { value, stamp: JSON.stringify([value, ...senders]), senders };
  }

  function fits(key: string, stamp: string, item?: Active) {
    return (key === prefix ? channels(item).stamp : winner(key, item)?.stamp ?? "") === stamp;
  }

  function stale(files?: ReadonlyMap<string, string>) {
    if (files) for (const [key, stamp] of files) if (is(key) && !fits(key, stamp)) return true;
    return false;
  }

  function behind(step: Step, files?: ReadonlyMap<string, string>) {
    const place = (id: string) => order.findIndex(one => one.id === id);
    return !!files && files.entries().some(([key, stamp]) => is(key) && !fits(key, stamp) &&
      (key === prefix ? channels().senders : [winner(key)?.spot[0]]).every(id => id === undefined || place(id) < place(step.id)));
  }

  function learn(roles: Set<string>, id: string) {
    if (roles.has(id)) return;
    roles.add(id);
    schedule = undefined;
  }

  const foreseen = new Map<string, Set<string>>();
  function foresee(name: string, id: string) {
    if (!api.using) return;
    const known = foreseen.get(name) ?? new Set();
    if (known.has(id)) return;
    foreseen.set(name, known.add(id));
    for (const sender of likely(new Map([[name, ""]]), api.plan().values())) api.using(id, sender);
  }

  function read(name: string, spot: Spot, item?: Active) {
    learn(readers, spot[0]);
    foresee(name, spot[0]);
    if (name === prefix) {
      const { value, stamp, senders } = channels(item);
      if (api.using) for (const sender of senders) api.using(spot[0], sender);
      return { key: name, value, stamp };
    }
    const voice = winner(name, item);
    if (voice && api.using) api.using(spot[0], voice.spot[0]);
    let value = voice?.value ?? null;
    if (local && (!voice || !local.members.has(voice.spot[0]))) {
      const key = JSON.stringify([name, ...spot]);
      if (!local.received.has(key)) {
        const stream = new Stream(() => api.changed(spot[0]));
        streams.set(key, { id: local.id, name, spot, stream });
        stream.offer(value);
        local.received.set(key, stream.read(value, api.clocks, local.clock));
        const newer = top(live.get(name));
        const sent = newer && local.sounds?.get(newer);
        if (newer && (newer !== voice || sent)) stream.offer(newer.value, sent);
      }
      value = local.received.get(key) ?? null;
    }
    return { key: name, value, stamp: voice?.stamp ?? "" };
  }

  function claim(name: string, spot: Spot, value: unknown, run?: Run) {
    let call: Call | undefined;
    if (run?.item && (is(name) || name.startsWith("sound:"))) {
      call = calls.get(run.item) ?? { key: JSON.stringify(spot), sent: new Map() };
      calls.set(run.item, call);
    }
    const air = tableFor(name), table = !call && changes(true) || air, key = call?.key ?? JSON.stringify(spot);
    const voices = new Map(call ? voicesFor(name, call) : table.get(name) ?? air.get(name)), old = voices.get(key);
    const before = top(voices), by = watch.node?.draft;
    if (value === null) voices.delete(key);
    else if (!old || !sameValue(old.value, value)) {
      const start = old?.start ?? run?.start ?? (by && starts.get(by)) ?? ++serial;
      if (by && !run && !old) starts.set(by, start);
      const owner = is(name) ? local?.id ?? "" : "", since = old?.since ?? (local ? api.clocks.position(local.clock) : 0);
      const voice = { owner, since, spot, value, start, stamp: JSON.stringify([++serial, spot[0]]) };
      if (is(name)) shape(voice);
      voices.set(key, voice);
    }
    if (call) call.sent.set(name, { voice: voices.get(key), offered: value !== null || !!call.sent.get(name)?.offered });
    else if (old === voices.get(key)) return false;
    else if (voices.size || table !== air) table.set(name, voices);
    else table.delete(name);
    return top(voices) !== before;
  }

  function wrote(id: string, name: string, offered: boolean, key: string) {
    if (offered && local) {
      const senders = local.offered.get(name) ?? new Set();
      local.offered.set(name, senders.add(key));
    }
    learn(writers, id);
    if (api.using) for (const heard of [name, prefix]) for (const reader of foreseen.get(heard) ?? []) api.using(reader, id);
    let batch = writing.get(id);
    if (!batch) writing.set(id, batch = new Map());
    batch.set(name, offered ? turn : batch.get(name) ?? latest.get(id)?.get(name) ?? 0);
  }

  function write(name: string, spot: Spot, value: unknown, run?: Run) {
    const channel = is(name);
    if (run?.item?.expired || channel && (run?.cancelled || run?.closing)) return false;
    const won = claim(name, spot, snapshot(value, "write", true), run);
    if (channel && !run?.item) {
      const draft = run?.draft ?? watch.node?.draft;
      const apply = () => wrote(spot[0], name, value !== null, JSON.stringify(spot));
      if (draft?.notes) draft.notes.push(apply);
      else apply();
    }
    return won && (!api.using || channel);
  }

  function accept(run: Run) {
    const item = run.item, call = item && calls.get(item);
    if (!item || !call) return;
    calls.delete(item);
    if (run.cancelled || run.closing || item.expired) return;
    merge(local?.current ?? live, proposals(call), !!run.draft.film);
    for (const [name, { offered }] of call.sent) if (is(name)) wrote(run.step.id, name, offered, call.key);
  }

  function release(gone: (spot: Spot, name: string, value: unknown) => boolean, changed: (name: string) => void) {
    for (const [name, voices] of band()) for (const voice of voices.values()) {
      if (gone(voice.spot, name, voice.value) && claim(name, voice.spot, null)) changed(name);
    }
  }

  function queue(size: number) {
    const rows: Uint32Array[] = [];
    do {
      size = Math.ceil(size / 32);
      rows.push(new Uint32Array(size));
    } while (size > 1);
    return {
      add(index: number) {
        for (const row of rows) {
          const bit = 1 << index;
          index >>>= 5;
          const before = row[index];
          row[index] |= bit;
          if (before) break;
        }
      },
      take() {
        let index = 0;
        for (let i = rows.length - 1; i >= 0; i--) {
          const bits = rows[i][index];
          if (!bits) throw Error("A loop needs a delayed cable");
          index = index * 32 + 31 - Math.clz32(bits & -bits);
        }
        const first = index;
        for (const row of rows) {
          index >>>= 5;
          row[index] &= row[index] - 1;
          if (row[index]) break;
        }
        return first;
      },
    };
  }

  function sameSenders(a: Senders, b: Senders) {
    if (a.size !== b.size) return false;
    for (const [name, list] of a) {
      const other = b.get(name);
      if (list.size !== other?.size) return false;
      for (const [from, strength] of list) if (other.get(from) !== strength) return false;
    }
    return true;
  }

  function prepare(steps: readonly Step[]) {
    const sending: [string, number][] = [], receiving = new Map<number, Set<string>>();
    for (const [i, { id, entry, args }] of steps.entries()) {
      for (const [name, send] of Object.entries(entry.interface.channels ?? {})) {
        (send ? writers : readers).add(id);
        const key = args?.[name];
        if (typeof key !== "string" || !is(key)) continue;
        const address = unescapeName(key);
        if (send) sending.push([address, i]);
        else {
          if (!receiving.has(i)) receiving.set(i, new Set());
          receiving.get(i)!.add(address);
        }
      }
    }
    before = new Map();
    if (!readers.size || !writers.size) return () => steps;
    const n = steps.length, index = new Map(steps.map(({ id }, i) => [id, i]));
    const cables = steps.map((): number[] => []), needs = new Uint32Array(n), feeds = new Set(writers);
    for (const [i, step] of steps.entries()) for (const [, from] of step.wires) if (!from.late) {
      const before = index.get(from.node);
      if (before !== undefined) {
        cables[before].push(i);
        needs[i]++;
      }
    }
    for (const id of feeds) {
      const i = index.get(id);
      if (i !== undefined) for (const [, from] of steps[i].wires) if (!from.late) feeds.add(from.node);
    }
    const rank = steps.map(({ id }, i) => !readers.has(id) ? i : (feeds.has(id) ? n : 2 * n) + i);
    const byId = [...index.keys()].sort().map(id => index.get(id)!), tie = new Uint32Array(n);
    byId.forEach((i, j) => tie[i] = 3 * n + j);
    const listening = [...index].filter(([id]) => readers.has(id)).map(([id, to]) => {
      const fixed = receiving.get(to);
      return { id, to, fixed, names: new Set(fixed) };
    });
    let previous: Senders | undefined;

    function sources() {
      const senders: Senders = new Map();
      const held = Number.MAX_SAFE_INTEGER;
      function send(name: string, from: number | undefined, strength: number) {
        if (from === undefined) return;
        let group = senders.get(name);
        if (!group) senders.set(name, group = new Map());
        group.set(from, strength);
      }
      for (const [name, from] of sending) send(name, from, 0);
      for (const sent of [latest, writing]) for (const [id, names] of sent) for (const [name, last] of names) send(name, index.get(id), last);
      for (const [name, group] of past) if (is(name)) {
        for (const { spot } of group.values()) send(name, index.get(spot[0]), held);
        send(name, index.get(top(group)!.spot[0]), Infinity);
      }
      const turns = new Set<number>();
      for (const list of senders.values()) for (const strength of list.values()) if (strength && strength < held) turns.add(strength);
      if (turns.size) {
        const ranks = new Map([...turns].sort((a, b) => a - b).map((turn, i) => [turn, i + 1]));
        for (const list of senders.values()) for (const [from, strength] of list) if (ranks.has(strength)) list.set(from, ranks.get(strength)!);
      }
      return senders;
    }

    return (reads: Reads) => {
      const senders = sources();
      let changed = !previous || !sameSenders(senders, previous);
      for (const { id, fixed, names } of listening) {
        const files = reads.get(id);
        for (const name of names) if (!fixed?.has(name) && !files?.has(name)) {
          names.delete(name);
          changed = true;
        }
        if (files) for (const name of files.keys()) if (is(name) && !names.has(name)) {
          names.add(name);
          changed = true;
        }
      }
      if (!changed) return order;
      const sorted = sort(senders);
      previous = senders;
      return sorted;
    };

    function sort(senders: Senders) {
      const after = steps.map((): number[] => []), wires = needs.slice(), links = new Int32Array(n);
      function link(from: number, to: number) {
        after[from].push(to);
        links[to]++;
      }
      const ready = queue(n * 4), placed: Step[] = [];
      const groups: (Group | undefined)[] = [];
      let pending: number[] | undefined = byId, free = 0;
      function offer(i: number) {
        if (wires[i] || links[i]) return;
        ready.add(rank[i]);
        free++;
      }
      function offerLoop(nodes: number[]) {
        let first = Infinity;
        for (const i of nodes) if (!wires[i] && links[i] > 0) first = Math.min(first, tie[i]);
        if (first < Infinity) ready.add(first);
      }
      function done(i: number, to: number) {
        const group = groups[to];
        if (group && group !== groups[i] && !--group.waits) offerLoop(group.nodes);
        offer(to);
      }
      function findLoops(nodes: number[], offer?: (nodes: number[]) => void) {
        const before = new Map<number, number[]>(), seen = new Set<number>(), finished: number[] = [];
        for (const i of nodes) {
          groups[i] = undefined;
          if (links[i] >= 0) before.set(i, []);
        }
        for (const start of before.keys()) if (!seen.has(start)) {
          const stack = [start];
          while (stack.length) {
            const i = stack.pop()!;
            if (i < 0) finished.push(~i);
            else if (!seen.has(i)) {
              seen.add(i);
              stack.push(~i);
              for (const edges of [cables[i], after[i]]) for (const to of edges) if (before.has(to)) {
                before.get(to)!.push(i);
                stack.push(to);
              }
            }
          }
        }
        for (const start of finished.reverse()) if (!groups[start]) {
          const group = groups[start] = { nodes: [start], waits: 0, weakest: Infinity };
          for (const i of group.nodes) for (const from of before.get(i)!) {
            if (!groups[from]) {
              groups[from] = group;
              group.nodes.push(from);
            } else if (groups[from] !== group) group.waits++;
          }
          if (!group.waits) offer?.(group.nodes);
        }
      }
      let possible: [from: number, to: number, strength: number][] = [];
      for (const { to, names } of listening) {
        for (const name of names.has(prefix) ? senders.keys() : names) {
          const group = senders.get(name);
          if (group) for (const [from, strength] of group) {
            if (strength === Infinity) link(from, to);
            else possible.push([from, to, strength]);
          }
        }
      }
      while (possible.length) {
        for (const [from, to] of possible) after[from].push(to);
        findLoops(byId);
        for (const [from, to, strength] of possible) {
          after[from].pop();
          const group = groups[from]!;
          if (group === groups[to]) group.weakest = Math.min(group.weakest, strength);
        }
        possible = possible.filter(([from, to, strength]) => {
          if (groups[from] === groups[to]) return strength > groups[from]!.weakest;
          link(from, to);
          return false;
        });
        groups.length = 0;
      }
      for (let i = 0; i < n; i++) offer(i);
      while (placed.length < n) {
        if (!free && pending) {
          findLoops(pending, offerLoop);
          pending = undefined;
        }
        const next = ready.take(), i = next < 3 * n ? next % n : byId[next - 3 * n];
        if (next < 3 * n) free--;
        else pending = groups[i]!.nodes;
        links[i] = -1;
        placed.push(steps[i]);
        for (const to of cables[i]) { wires[to]--; done(i, to); }
        for (const to of after[i]) { links[to]--; done(i, to); }
      }
      before = new Map();
      const positions = new Map(placed.map((step, i) => [step, i]));
      for (const { to, names } of listening) for (const name of names.has(prefix) ? senders.keys() : names) {
        for (const from of senders.get(name)?.keys() ?? []) {
          if (from === to) continue;
          const a = steps[from], b = steps[to];
          const [earlier, later] = positions.get(a)! < positions.get(b)! ? [a, b] : [b, a];
          if (!before.has(later)) before.set(later, []);
          before.get(later)!.push(earlier.id);
        }
      }
      return placed;
    }
  }

  function arrange(steps: readonly Step[], number: number, reads: Reads) {
    if (local || number !== tick) {
      tick = local ? undefined : number;
      past = local?.intake ?? new Map(band());
      for (const { id } of steps) {
        const batch = writing.get(id);
        if (batch) latest.set(id, batch);
        writing.delete(id);
      }
      turn++;
    } else if (steps === arranged) return order;
    if (steps !== arranged || !schedule) schedule = prepare(steps);
    arranged = steps;
    return order = schedule(reads);
  }

  function plain(kind: Kind): Kind {
    if (kind.type === "literal") return typeof kind.literal === "boolean" ? boolean() : typeof kind.literal === "number" ? number() : typeof kind.literal === "string" ? string() : any();
    if (kind.fields) return struct(Object.fromEntries(Object.entries(kind.fields).map(([key, type]) => [key, plain(type)])));
    if (kind.type === "array" && kind.items) return array(plain(kind.items));
    return kind;
  }

  const kinds = new WeakMap<Voice, Kind>();
  function shape(voice: Voice) {
    const kind = kinds.get(voice) ?? plain(valueShape(voice.value));
    kinds.set(voice, kind);
    return kind;
  }

  function announce() {
    const next = new Map<string, readonly [string, Kind]>();
    let changes = false;
    for (const [address, voices] of live) {
      if (!is(address)) continue;
      const winner = top(voices);
      if (!winner) continue;
      const id = winner.spot[0], kind = shape(winner), earlier = announced.get(address);
      if (earlier?.[0] !== id || !sameValue(earlier[1], kind)) changes = true;
      next.set(address, [id, kind]);
    }
    if (!changes && next.size === announced.size) return;
    announced = next;
    return Object.fromEntries(next.entries().map(([address, voice]) => [address.slice(prefix.length), voice]));
  }

  function reset() {
    lanes.clear();
    streams.clear();
    live.clear();
    past = new Map();
    readers.clear();
    writers.clear();
    latest.clear();
    writing.clear();
    foreseen.clear();
    turn = 1;
    released.clear();
    staged = tick = arranged = schedule = undefined;
  }

  function senders(files?: ReadonlyMap<string, string>, required?: Map<string, string | undefined>) {
    const sources: string[] = [];
    for (const [name, stamp] of files ?? []) if (is(name)) {
      if (stamp) sources.push(...JSON.parse(stamp).slice(1));
      if (required) for (const [key, { id, fault }] of released) {
        if (name !== prefix && key !== name) continue;
        if (fault) required.set(id, fault);
        else if (name === prefix || !stamp) sources.push(id);
      }
    }
    return sources;
  }

  function likely(files: ReadonlyMap<string, string> | undefined, plan: Iterable<Step>) {
    const heard = (name: string) => is(name) && !!files && (files.has(prefix) || files.has(name));
    return Iterator.from(plan).filter(({ id, args, entry: { interface: { channels, unused } } }) =>
      Object.entries(channels ?? {}).some(([key, send]) => {
        const address = args?.[key];
        return send && !unused?.includes(key) && typeof address === "string" && heard(unescapeName(address));
      }) || [latest, writing].some(sent => sent.get(id)?.keys().some(heard))).map(({ id }) => id);
  }

  return {
    begin, within, finish, subscriptions, broadcasts, receive, read, write, release, claim, accept, before: (step: Step) => before.get(step), behind, arrange, reset, is, start: () => ++serial,
    released,
    delays(measure: (from: string, to: string, stream: Stream) => void) {
      for (const { id, name, stream } of streams.values()) if (stream.presented !== undefined) {
        const voice = top(live.get(name));
        if (voice) measure(voice.owner, id, stream);
      }
    },
    pending: (id: string) => streams.values().some(reader => reader.id === id && reader.stream.pending),
    fault: (id: string) => streams.values().find(reader => reader.spot[0] === id && reader.stream.fault)?.stream.fault,
    forget(gone: (spot: Spot, name: string) => boolean) {
      for (const [key, reader] of streams) if (gone(reader.spot, reader.name)) streams.delete(key);
    },
    leave(id: string) {
      for (const air of lanes.values()) (air.left ??= new Set()).add(id);
      latest.delete(id);
      writing.delete(id);
      if (readers.delete(id)) schedule = undefined;
      if (writers.delete(id)) schedule = undefined;
    },
    fail(spot: Spot, fault?: string) {
      for (const [key, group] of past) if (is(key)) {
        const winner = top(group)!.spot;
        if (spot.every((part, i) => part === winner[i])) released.set(key, { id: spot[0], fault });
      }
    },
    winner, fits, stale, likely,
    claims(name: string) {
      const table = band(), group = table.get(name);
      if (!name.startsWith("midi:")) return group ? [group] : [];
      return table.entries().filter(([key]) => key.startsWith(name + "\0")).map(([, group]) => group).toArray();
    },
    top,
    move(place: (path: string) => string) {
      for (const [name, voices] of [...live]) if (place(name) !== name) {
        live.delete(name);
        live.set(place(name), voices);
      }
    },
    holds: () => [...streams.values().map(reader => reader.stream.held), ...[live, past, ...lanes.values().flatMap(air => [air.current, air.intake])].flatMap(from => [...from.values()].flatMap(voices => [...voices.values()].map(({ value }) => value)))],
    senders, announce,
    earlier(files?: ReadonlyMap<string, string>) {
      for (const [name, stamp] of files ?? []) if (is(name) && stamp && top(live.get(name))?.stamp !== stamp) return true;
      return false;
    },
    sample: (name: string) => top(live.get(prefix + name))?.value,
    publish() {
      if (api.using) return;
      const next = new Map<string, Voice>(), news: [string, unknown][] = [];
      for (const [name, voices] of live) if (name.startsWith("page:")) {
        const voice = top(voices);
        if (!voice) continue;
        next.set(name, voice);
        if (voice !== sent.get(name)) news.push([name.slice(5), voice.value]);
      }
      for (const name of sent.keys()) if (!next.has(name)) news.push([name.slice(5), null]);
      sent = next;
      if (news.length) return news;
    },
    type(name: string) {
      const voice = top((watch.node ? local?.intake ?? past : live).get(unescapeName(name)));
      return voice && shape(voice);
    },
  };
};
