import { convert, ending, leave, short, standard, stereo, type Conversion, type Ending } from "../libraries/core/blocks.ts";
import type { Sound } from "../libraries/core/index.ts";
import type { Clock, Clocks, Draft, Errand, Radio, Spot } from "./types.ts";

export type Intake = readonly [
  parts: readonly (readonly [device: string, generation: number, lost: number])[],
  changes: readonly (readonly [device: string, input: boolean, status: { Ok: number } | { Err: string }])[],
  losses: readonly (readonly [device: string, group: string, lost: number])[],
];
interface Queue { parts: (Float32Array | number)[]; offset: number; size: number; end?: Ending }
interface Loss { lost: number; clean: number }
interface Feed extends Queue {
  epoch?: number; readonly loss: Loss;
  seen?: { clock: Clock; missing: boolean; block: Sound | null };
}
interface Destination { readonly group: string; readonly names: Set<string> }
interface Writer extends Queue { readonly pair: number; readonly spot: Spot; readonly owner?: { name: string; key: string }; readonly group: string; readonly name: string; state?: Conversion; active?: boolean; behind?: number }
export interface Stream { readonly pairs: number; readonly device: string; readonly group: string; readonly start: number; readonly end: number }

export default (clocks: Clocks, radio: Radio, page: boolean, news: () => void) => {
  "use strict";
  const devices = new Map<string, Map<string, Feed>>(), writers = new Map<string, Writer>();
  const removed = new Map<string, { name: string; group: string; pair: number; end: Ending; spot: Spot }>();
  const missing = new Map<string, string>(), widths = new Map<string, number>(), faults = new Map<string, string>(), losses = new Map<string, Loss>();
  const direct = new Map<string, { group: string; names: Map<string, number> }>(), writing = new WeakMap<Draft, Map<string, number>>();
  const label = (name: string) => name.split("\0")[0];
  const outgoing: Stream[] = [], blocks: Float32Array[] = [], retry = new Set<string>();
  const subscriptions = new Map<string, Destination>();
  const queue = (): Queue => ({ parts: [], offset: 0, size: 0 });
  const limit = standard * 2 * 4, forgiven = standard * 5;
  let version = 0, generation = 0;
  const add = (q: Queue, data: Float32Array) => {
    if (!data.length) return;
    q.parts.push(data);
    q.size += data.length;
  };

  function heard(loss: Loss, lost: number, clean: number) {
    const before = loss.lost;
    loss.clean = (lost ? 0 : loss.clean) + clean;
    loss.lost = loss.clean < forgiven ? loss.lost + lost : 0;
    if (before !== loss.lost) news();
    return loss;
  }

  const fresh = ({ seen, loss }: Pick<Feed, "seen" | "loss">): Feed => ({ ...queue(), seen, loss });

  function take(q: Queue, count: number, sum?: Float32Array) {
    const block = sum ?? stereo(count);
    if (sum && count) q.end = undefined;
    for (let i = 0; i < block.length && q.size;) {
      const part = q.parts[0], length = typeof part === "number" ? part : part.length;
      const size = Math.min(length - q.offset, block.length - i);
      if (typeof part !== "number") {
        if (sum) {
          for (let j = 0; j < size; ++j) {
            const value = part[q.offset + j];
            if (Number.isFinite(value)) block[i + j] += value;
          }
          if (i + size === block.length) q.end = ending(part[q.offset + size - 2], part[q.offset + size - 1]);
        } else block.set(part.subarray(q.offset, q.offset + size), i);
      }
      q.size -= size;
      q.offset += size;
      if (q.offset === length) {
        q.parts.shift();
        q.offset = 0;
      }
      i += size;
    }
    return block;
  }

  function read(name: string, scope: string | undefined, clock: Clock) {
    const feeds = devices.get(name) ?? new Map<string, Feed>(), group = scope ?? "";
    devices.set(name, feeds);
    const feed = feeds.get(group) ?? fresh({ loss: { lost: 0, clean: 0 } });
    feeds.set(group, feed);
    if (feed.seen?.clock !== clock) {
      const block = feed.epoch === undefined ? null : Object.freeze({ rate: standard, samples: take(feed, clocks.span(standard, clock).count) });
      feed.seen = { clock, missing: missing.has(name), block };
    }
    if (feed.seen.missing) throw "This sound input is unavailable: " + name;
    return feed.seen.block;
  }

  function saw(id: string, files?: ReadonlyMap<string, string>, draft?: Draft) {
    if (draft?.ticking) {
      const names = writing.get(draft);
      if (names) direct.set(id, { names, group: draft.scope ?? "" });
      else direct.delete(id);
    }
    const names = files && [...files.keys()].filter(is);
    if (names?.length) subscriptions.set(id, { group: draft?.scope ?? subscriptions.get(id)?.group ?? "", names: new Set(names) });
    else subscriptions.delete(id);
  }
  const is = (name: string) => name.startsWith("sound:");
  const stamp = () => String(version);

  function receive([parts, changes, dropped]: Intake, data: readonly Uint8Array[]) {
    if (parts.length || changes.length) version++;
    if (changes.length) news();
    for (const [device, group, lost] of dropped) {
      const key = JSON.stringify(["sound:" + device, group]);
      losses.set(key, heard(losses.get(key) ?? { lost: 0, clean: 0 }, lost, 0));
    }
    for (const [device, input, status] of changes) {
      const name = "sound:" + device, key = input ? name : "to " + name;
      if ("Ok" in status) {
        missing.delete(key);
        if (!input) widths.set(name, status.Ok);
      } else {
        missing.set(key, status.Err);
        if (input) {
          const feeds = devices.get(name);
          if (feeds) for (const [group, feed] of feeds) feeds.set(group, fresh(feed));
        } else {
          for (const [id, writer] of writers) if (writer.name === name) writers.delete(id);
          for (const [id, writer] of removed) if (writer.name === name) removed.delete(id);
        }
      }
    }
    parts.forEach(([device, epoch, lost], index) => {
      const bytes = data[index], samples = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
      const feeds = devices.get("sound:" + device);
      if (!feeds) return;
      for (const [group, prior] of feeds) {
        const feed: Feed = prior.epoch === epoch ? prior : { ...fresh(prior), epoch };
        feeds.set(group, feed);
        let gone = lost;
        if (lost) {
          feed.parts.push(2 * lost);
          feed.size += 2 * lost;
        }
        if (feed.size > 16 * 1024 * 1024 || feed.parts.length > 8192) {
          gone += feed.parts.reduce<number>((n, part, i) => typeof part === "number" ? n : n + part.length - (i ? 0 : feed.offset), 0) / 2;
          feed.parts = [feed.size];
          feed.offset = 0;
        }
        add(feed, samples);
        heard(feed.loss, gone, samples.length / 2);
      }
    });
  }

  function flush(writer: Writer) {
    if (!writer.state?.delay) return;
    const { source: rate, delay } = writer.state;
    add(writer, convert({ rate, samples: stereo(0) }, standard, writer.state, 2 * delay).sound.samples);
    writer.state = undefined;
  }

  function write(name: string, spot: Spot, block: Sound | null, more: boolean, draft: Draft, run?: Errand, pair = 0) {
    const key = JSON.stringify(spot), group = draft.scope ?? "", turn = generation;
    if (!block) {
      radio.claim(name, spot, null, run);
      return false;
    }
    let root = draft;
    while (root.outer) root = root.outer;
    if (!writing.has(root) && faults.delete(spot[0])) news();
    if (page) pair = 0;
    writing.set(root, (writing.get(root) ?? new Map()).set(name, pair));
    if (missing.has("to " + name)) {
      if (root.ticking) retry.add(name.slice(6));
      return false;
    }
    const { count, empty } = clocks.span(standard, run?.clock);
    if (empty || !more && !radio.claim(name, spot, block, run)) return false;
    if (!block.samples.length && short(block.rate, standard, count)) return false;
    const room = limit + 2 * count;
    const commit = () => {
      if (turn !== generation || run?.cancelled || run?.closing) return;
      if (!more && radio.winner(name)?.value !== block) return;
      const id = JSON.stringify([group, name, key, more, pair]);
      const writer: Writer = writers.get(id) ?? { ...queue(), pair, name: page ? "sound:" : name, spot, group, owner: more ? undefined : { name, key } };
      if (writer.state && writer.state.source !== block.rate) flush(writer);
      if (writer.size + block.samples.length * standard / block.rate > room + 2) {
        news();
        faults.set(spot[0], "More sound arrived than could be played at " + label(name));
        return;
      }
      writer.active = true;
      const { sound, state } = convert(block, standard, writer.state);
      writer.state = state;
      add(writer, sound.samples);
      removed.delete(id);
      writers.set(id, writer);
    };
    (draft.audio ??= []).push(commit);
    return !!block.samples.length;
  }

  function retire(key: string, { name, group, pair, end, spot }: Writer) {
    writers.delete(key);
    if (end) removed.set(key, { name, group, pair, end, spot });
  }

  function finish(group: string, clock: Clock, origin: number) {
    if (!writers.size) return false;
    const { first, count } = clocks.span(standard, clock), buses = new Map<string, Writer[]>();
    const listenFrom = clock.elapsed?.listenFrom ?? 0;
    const end = origin + clocks.position(clock), start = end - clock.delta;
    let pending = false;
    for (const [key, writer] of writers) {
      if (writer.group !== group) continue;
      const { name, owner } = writer;
      if (!writer.active || owner && JSON.stringify(radio.winner(owner.name)?.spot) !== owner.key) {
        retire(key, writer);
        continue;
      }
      const bus = buses.get(name);
      if (bus) bus.push(writer);
      else buses.set(name, [writer]);
    }
    for (const [name, bus] of buses) {
      let behind = 0;
      for (const writer of bus) behind = Math.max(behind, writer.behind ?? 0);
      const due = count + behind, skip = Math.max(0, Math.round(listenFrom * standard) - first + behind);
      let length = due;
      for (const writer of bus) {
        const missing = due - writer.size / 2;
        const shortage = short(writer.state?.source ?? standard, standard, missing, writer.state?.balance);
        if (shortage) flush(writer);
        else length = Math.min(length, writer.size / 2);
      }
      const sockets = [...new Set(bus.map(writer => writer.pair))].sort((a, b) => a - b);
      const size = Math.max(0, length - skip), samples = stereo(size * sockets.length);
      const lanes = sockets.map((_, i) => samples.subarray(2 * size * i, 2 * size * (i + 1)));
      for (const writer of bus) {
        if (skip) take(writer, Math.min(skip, length));
        take(writer, size, lanes[sockets.indexOf(writer.pair)]);
        if (skip && length <= skip) writer.end = undefined;
        writer.active = false;
        writer.behind = due - length;
        if (writer.size > limit) {
          news();
          faults.set(writer.spot[0], "More sound arrived than could be played at " + label(name));
          writer.parts = [];
          writer.size = writer.offset = 0;
        }
        pending ||= writer.size > 0 || !!writer.state;
      }
      if (length > skip) {
        for (const [id, old] of removed) if (old.group === group && old.name === name) {
          const lane = lanes[sockets.indexOf(old.pair)];
          const moved = bus.some(writer => writer.pair !== old.pair && JSON.stringify(writer.spot) === JSON.stringify(old.spot));
          const end = lane && !moved && leave(old.end, lane, standard);
          if (end) old.end = end;
          else removed.delete(id);
        }
        const pairs = sockets.reduce((mask, pair) => mask | 1 << pair, 0) >>> 0;
        outgoing.push({ pairs, device: name.slice(6), group, start: Math.max(origin + listenFrom, start - behind / standard), end: end - (due - length) / standard });
        blocks.push(samples);
        const loss = losses.get(JSON.stringify([name, group]));
        if (loss) heard(loss, 0, length - skip);
      }
    }
    for (const [id, old] of removed) if (old.group === group && !buses.has(old.name)) removed.delete(id);
    return pending;
  }

  function deliver(json: object, more: readonly Uint8Array[] = []) {
    const names = new Set(subscriptions.values().flatMap(input => input.names));
    for (const [name, feeds] of devices) {
      if (!names.has(name)) devices.delete(name);
      else for (const group of feeds.keys())
        if (!subscriptions.values().some(input => input.group === group && input.names.has(name))) feeds.delete(group);
    }
    const extra = names.size || outgoing.length || retry.size ? { inputs: [...names].map(name => name.slice(6)), audio: outgoing.splice(0), retry: retry.size ? [...retry] : undefined } : undefined;
    retry.clear();
    const text = JSON.stringify(extra ? { ...json, ...extra } : json);
    return blocks.length || more.length ? { json: text, blocks: [...blocks.splice(0), ...more] } : text;
  }

  function release(gone: (spot: Spot) => boolean) {
    for (const [key, writer] of writers) if (gone(writer.spot)) retire(key, writer);
    for (const [id, old] of removed)
      if (!writers.values().some(w => w.group === old.group && w.name === old.name)) removed.delete(id);
  }

  function reset() {
    generation++;
    version++;
    radio.release((_, name) => is(name), () => {});
    devices.clear();
    subscriptions.clear();
    missing.clear();
    widths.clear();
    faults.clear();
    direct.clear();
    losses.clear();
    writers.clear();
    retry.clear();
    removed.clear();
    blocks.length = outgoing.length = 0;
  }

  return {
    write, read, receive, deliver, finish, release, reset, is, stamp, saw,
    leave(id: string) { faults.delete(id); direct.delete(id); subscriptions.delete(id); },
    fault(id: string) {
      const output = direct.get(id);
      if (output) for (const [name, pair] of output.names) {
        const issue = missing.get("to " + name), channels = widths.get(name);
        if (issue || channels !== undefined && channels < 2 * pair + 2 && name.includes("\0")) {
          const card = label(name).slice(6) || "System default", numbers = 2 * pair + 1 + "–" + (2 * pair + 2);
          if (issue) return card + (name.includes("\0") ? " " + numbers : "") + " — " + issue;
          return card + " has " + channels + (channels === 1 ? " output." : " outputs.") + " Pair " + numbers + " is unavailable.";
        }
        const lost = losses.get(JSON.stringify([name, output.group]))?.lost;
        if (lost) return "This group lost " + lost + " frames at " + label(name);
      }
      const input = subscriptions.get(id);
      if (input) for (const name of input.names) {
        const lost = devices.get(name)?.get(input.group)?.loss.lost;
        if (lost) return "The sound input lost " + lost + " frames at " + label(name);
      }
      return faults.get(id);
    },
  };
};
