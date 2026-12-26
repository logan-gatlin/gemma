import { cached, digest } from "../libraries/core/transfer.ts";
import { fileFault } from "../libraries/core/internal.ts";
import type { Picture } from "../libraries/core/index.ts";
import type { Held, Message, Piece, Raw, Source, Value } from "./schemes.ts";
import type { Doer, Errand, Fault, Given, Mode, Office, Outside, Plan, RanAt, Receipt, Reply, Schemes, Shown, Spot, Thread, Told, Trail, Values } from "./types.ts";

type News = readonly [control: string, value: unknown, trouble?: string | null];
interface Shape { readonly buttons?: readonly { readonly pressed: boolean }[]; readonly down?: boolean; readonly wheel?: number }
interface Seen { readonly stamp: string; at: number; readonly since: number; readonly first: number }
interface Pile { readonly spot?: Spot; list: unknown[]; size: number; wheel: number; full?: boolean }
interface Entry extends Source {
  readonly key: string; held: Held; stamp: string; disk: string; from: number; asked: number; loading: boolean; loose?: boolean; tries: number; tags?: Record<string, string>; queue?: Pile; trouble?: string;
  readonly lent: Map<string, { readonly from: Held; readonly value: unknown }>; readonly piles: Map<string, Pile>;
}
interface Claims { readonly holders: Map<string, { readonly spot: Spot; readonly value: Value | null }>; top?: string; last?: Value | null; broken?: boolean }
interface Ahead extends Claims { readonly by: object | null; readonly acts: { readonly stamp: string; readonly piece: Piece }[] }
interface Goal extends Source, Claims { readonly key: string; readonly users: Map<string, number>; waits: (readonly [order: number, size: number])[]; ahead?: Ahead; stamp?: string; disk?: string; fault: string | null; lit?: boolean; open?: boolean; down?: boolean }
interface Loaded { readonly status?: number; readonly large?: number; readonly bytes?: Uint8Array | null; readonly tags?: Record<string, string> }
type Fetched = Told | { readonly size: number | null; readonly refused: boolean };
interface Load extends ReturnType<Schemes["origin"]> { size?: number | null; refused?: boolean; readonly ids: Map<string, number>; waits: { readonly id: string; readonly asks: boolean; answer(told: Told): void }[] }
type Done =
  | readonly ["written", key: string, order: number, stamp: string, trouble: Fault | null, broken: boolean] | readonly ["loaded", address: string, answer: Loaded] | readonly ["line", ...News] | readonly ["fetched", address: string, answer: Fetched];
interface Surroundings extends Pick<Given, "clocks" | "disk" | "office" | "resolve" | "watch">, Pick<Values, "fail"> {
  readonly schemes: Schemes;
  again(id: string): void; mode(): Mode; news(): void; note(act: () => void): void; place(): Spot | undefined; see(address: string, still: boolean): Picture | null; trouble(address: string): string | null | undefined; useDevice(): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { schemes, clocks: { wall }, disk, office, watch, again, note, place, see, trouble, useDevice } = api, fail: Values["fail"] = api.fail;
  const { parse, cast, still, shaped, refused, laid, lent, packed, labelled, origin, answerTo, keyOf, weigh, line, local, sight } = schemes;
  const { promises, readdirSync, readFileSync, statSync } = process.getBuiltinModule("node:fs");
  const { basename, dirname } = process.getBuiltinModule("node:path");
  const ROUND = 1000, SETTLED = 100, RESTLESS = 2000, GLANCE = 20, BATCH = 64, HELD = 3000, PATIENCE = 500, SOON = 5000, LATER = 600_000, LARGE = 1e7, MOST = 64e6, MOVED = "moved";
  const SCREEN = "screen:", CAMERA = "camera:", NONE: readonly unknown[] = Object.freeze([]);

  const seen = new Map<string, Seen>(), entries = new Map<string, Entry>(), goals = new Map<string, Goal>(), reads = new Map<string, Map<string, string>>(), known = new Set<string>();
  const opened = new Map<string, Iterable<string>>(), touched = new Set<string>(), fresh = new Set<string>(), taken = new Map<string, { readonly name: string; readonly ids: Set<string> }>(), loads = new Map<string, Load>();
  let tuned = new Set<string>(), looking = false, looked = -Infinity, desk: Office | undefined, orders = 0, refs: ReadonlySet<string> = new Set(), moves = false, later: (() => boolean)[] = [];
  let says: (readonly [address: string, messages: readonly (readonly number[])[], more: boolean])[] = [], told = "", playing = false, turned: number | undefined;

  const post = (...order: Parameters<Office["post"]>) => (desk ??= office()).post(...order);
  const bufferOf = ({ buffer, byteOffset, byteLength }: Uint8Array) => Buffer.from(buffer, byteOffset, byteLength);
  const owned = (value: unknown): unknown => value instanceof Uint8Array ? bufferOf(value) : Array.isArray(value) ? value.map(owned) : value;
  const settled = ({ at, since, first }: Seen) => at - since >= SETTLED || since - first >= RESTLESS;
  const under = (spot: Spot, prefix: Spot) => prefix.every((part, i) => spot[i] === part);

  async function look(paths: ReadonlySet<string>) {
    looking = true;
    for (const path of seen.keys()) if (!paths.has(path)) seen.delete(path);
    const all = [...paths];
    for (let i = 0; i < all.length; i += BATCH) await Promise.all(all.slice(i, i + BATCH).map(async path => {
      const stamp = await disk.look(path), at = wall(), old = seen.get(path);
      if (old?.stamp === stamp) old.at = at;
      else seen.set(path, { stamp, at, since: at, first: old && !settled(old) ? old.first : at });
    }));
    looked = wall();
    looking = false;
  }

  function differs(key: string, stamp: string, from: number) {
    const file = seen.get(key);
    return !!file && file.at > from && file.stamp !== stamp && settled(file);
  }

  const outdated = (id: string) => reads.get(id)?.entries().some(([key, stamp]) => !fits(key, stamp)) ?? false;

  function moved(id: string, from: number, files: Iterable<readonly [path: string, stamp: string]> = reads.get(id) ?? []) {
    if (api.mode() !== "live") return outdated(id);
    for (const [key, stamp] of files) {
      const entry = entries.get(key), goal = goals.get(key), own = goal?.kind === "kept" && goal.users.has(id) && seen.get(key)?.stamp === goal.disk;
      if (entry && (entry.loose || !local(entry)) ? entry.stamp !== stamp : !own && differs(key, stamp, from)) return true;
    }
    return false;
  }

  function fits(key: string, stamp: string) {
    const goal = goals.get(key), entry = entries.get(key), act = goal && aheadOf(goal)?.acts.at(-1);
    if (act) return stamp === act.stamp;
    if (stamp === entry?.stamp) return true;
    if (entry && !local(entry)) return false;
    const now = disk.stamp(key);
    return stamp === now || !!goal && stamp === goal.stamp && now === goal.disk;
  }

  function saw(id: string, files?: Iterable<readonly [path: string, stamp: string]>, paths?: Iterable<string>) {
    if (!files && !reads.has(id)) return;
    known.add(id);
    moves = true;
    if (files) reads.set(id, new Map(files));
    else reads.delete(id);
    if (paths) {
      opened.set(id, paths);
      disk.opened?.(id, paths);
    } else opened.delete(id);
  }

  const readersOf = (key: string) => reads.entries().filter(([, files]) => files.has(key)).map(([id]) => id);

  function pour(pile: Pile, items: readonly unknown[]) {
    pile.size += items.reduce<number>((size, item) => size + weigh(item), 0);
    for (const item of items) pile.list.push(item);
    if (pile.size > MOST) Object.assign(pile, { list: [], size: 0, full: true });
    return !pile.full;
  }

  const tooMuch = ({ name }: Source) => `More came from ${name} than Gemma could keep`;
  const turnedBy = (value: unknown) => (value as Shape | null | undefined)?.wheel ?? 0;

  function renew(entry: Entry, held: Held) {
    const { kind, lent, piles } = entry, { value } = held;
    Object.assign(entry, { held, stamp: String(++orders) });
    lent.clear();
    for (const pile of piles.values()) if (kind === "news") pour(pile, value as readonly unknown[] ?? []);
    else pile.wheel += turnedBy(value);
    return readersOf(entry.key);
  }

  function change(entry: Entry, held: Held, own?: string) {
    if (entry.stamp && Bun.deepEquals(held, entry.held)) return;
    for (const id of renew(entry, held)) if (id !== own) touched.add(id);
  }

  function reload(entry: Entry) {
    const { key, kind, stamp, disk: old } = entry, now = disk.stamp(key);
    if (stamp && now === old) return;
    let held: Held;
    try {
      held = shaped(kind, kind === "folder" ? readdirSync(key, { withFileTypes: true }) : readFileSync(key));
    } catch (error) { held = refused(entry, error); }
    Object.assign(entry, { disk: now, from: wall() });
    change(entry, held);
  }

  async function load(entry: Entry) {
    const { key, name, kind, stamp, tags } = entry, start = wall();
    entry.loading = true;
    if (kind === "web") return post("load", name, { "user-agent": "Gemma", ...tags });
    for (;;) {
      const from = wall(), before = await disk.look(key);
      let held: Held;
      try {
        held = shaped(kind, kind === "folder" ? await promises.readdir(key, { withFileTypes: true }) : await promises.readFile(key) as Raw);
      } catch (error) { held = refused(entry, error); }
      if (entry.stamp !== stamp) break;
      if (before === await disk.look(key) || wall() - start >= RESTLESS) {
        Object.assign(entry, { disk: before, from });
        change(entry, held);
        break;
      }
      await Bun.sleep(GLANCE);
    }
    entry.loading = false;
  }

  function loaded(entry: Entry, { status = 0, large, bytes, tags = entry.tags }: Loaded) {
    const { name, host } = origin(entry.name), whole = !large && (bytes || status === 304), { held, tries } = entry;
    const trouble = large ? `${name} is larger than ${large} MB` : status ? `${host} doesn't give ${name} (${status})` : `${host} can't be reached`;
    Object.assign(entry, { from: wall(), loading: false, tags: [404, 410].includes(status) ? undefined : tags, tries: whole ? 0 : tries + 1 });
    change(entry, bytes && whole ? { value: bufferOf(bytes) } : whole || held.value && ![404, 410].includes(status) ? held : { fault: trouble });
  }

  function entryOf(source: Source, mode: Mode) {
    const key = keyOf(source);
    let entry = entries.get(key);
    if (!entry) {
      entries.set(key, entry = { ...source, key, held: { value: null }, stamp: "", disk: "", from: wall(), asked: 0, loading: false, tries: 0, lent: new Map(), piles: new Map() });
      if (line(source)) fresh.add(source.name);
    }
    entry.asked = wall();
    if (entry.loose && mode !== "rehearsal") Object.assign(entry, { loose: false, stamp: "" });
    if (entry.stamp || line(entry)) return entry;
    if (mode !== "live" && local(entry)) reload(entry);
    else if (!entry.loading) load(entry);
    return entry;
  }

  const stands = ({ kind, held }: Entry): Held => ({ value: kind === "news" ? NONE : held.value ?? null });

  function open(source: Source) {
    const { node } = watch, now = api.mode(), mode = node || now !== "live" ? now : "exact", live = mode === "live", id = node?.id ?? "";
    if (sight(source)) return see(source.name, !live);
    if (source.kind === "list" && live) useDevice();
    const entry = entryOf(source, mode), goal = goals.get(entry.key), acts = !live && goal && aheadOf(goal)?.acts || [];
    if (!live) stand(() => !entry.stamp && entry.loading);
    if (entry.kind === "kept" && !entry.stamp) throw { message: "Gemma still reads what was kept", passing: "late" } satisfies Fault;
    const held = live || !line(entry) ? laid(entry.held, acts.map(({ piece }) => piece)) : stands(entry), old = entry.lent.get(id);
    if (node?.draft) schemes.observed(node.draft, source, entry.key, acts.at(-1)?.stamp ?? entry.stamp);
    if (held.fault !== undefined) throw held.fault;
    if (old?.from === held) return old.value;
    const value = lent(source, held.value);
    entry.lent.set(id, { from: held, value });
    return value;
  }

  function unwritten(error: Fault & { readonly code?: string }, name: string) {
    const { code = "" } = error;
    if (code === "ENOENT") return `There is no such folder: ${dirname(name)}`;
    if (["EACCES", "EPERM", "EROFS"].includes(code)) return `Gemma may not write this file: ${name}`;
    return ["ENOSPC", "EDQUOT"].includes(code) ? `The disk is full: ${name}` : fileFault(error, name);
  }

  function written(key: string, order: number, stamp: string, trouble: Fault | null, broken: boolean) {
    const goal = goals.get(key), entry = entries.get(key);
    if (!goal) return;
    const { fault, label, name, kind } = goal;
    Object.assign(goal, { waits: goal.waits.filter(([number]) => number > order), disk: stamp, broken, fault: trouble && unwritten(trouble, label ?? name) });
    if (trouble) goal.last = undefined;
    if (entry && (kind === "kept" || entry.stamp === goal.stamp)) entry.disk = trouble ? "" : stamp;
    if (goal.fault !== fault) api.news();
  }

  function gather() {
    for (const done of desk?.news<Done>() ?? []) {
      const [what, name] = done;
      if (what === "written") written(name, done[2], done[3], done[4], done[5]);
      else if (what === "fetched") fetched(name, done[2]);
      else if (what === "loaded") {
        const entry = entries.get(name);
        if (entry) loaded(entry, done[2]);
      } else {
        const [, , value, trouble] = done;
        came([[name, value, trouble]]);
        if (value !== null && value !== true) post("heard", name, weigh(value));
        if (trouble || value === true) came([["to " + name, null, trouble]]);
      }
    }
    later = later.filter(act => !act());
  }

  function stand(waits: () => unknown) {
    const start = wall(), before = watch.awaited, awaited = watch.awaited = () => wall() - start;
    for (gather(); waits(); gather()) {
      watch.beat();
      desk?.pause(PATIENCE);
    }
    watch.rested += awaited();
    watch.awaited = before;
  }

  const pending = () => goals.values().some(({ waits }) => waits.length);
  const working = () => later.length > 0 || pending() || loads.values().some(({ size }) => size === undefined);
  const drain = () => stand(pending);

  function tune(controls?: string[]) {
    const names = new Set<string>();
    const add = ({ name, socket }: Source, to = "") => {
      if (!socket) controls?.push(to + name);
      else if (playing) names.add(name);
    };
    for (const entry of entries.values()) if (line(entry)) add(entry);
    for (const goal of goals.values()) if (line(goal) || goal.name.startsWith(SCREEN) && isShown(goal)) add(goal, "to ");
    if (names.size !== tuned.size || !names.isSubsetOf(tuned)) post("listen", tuned = names);
  }

  function poll() {
    gather();
    tune();
    const paths = new Set(refs.values().filter(key => !entries.has(key))), waits = tuned.size || working() ? [GLANCE] : [];
    for (const entry of entries.values()) {
      const { key, disk, from, kind, loading, loose, tries } = entry;
      if (kind === "web") {
        const wait = loading ? GLANCE : from + (tries ? Math.min(LATER, SOON * 2 ** (tries - 1)) : LATER) - wall();
        if (wait <= 0) load(entry);
        waits.push(Math.max(GLANCE, wait));
      }
      if (!local(entry) || loose) continue;
      paths.add(key);
      if (!loading && differs(key, disk, from)) load(entry);
    }
    if (paths.size) {
      const wait = looked + (seen.values().every(settled) ? ROUND : SETTLED) - wall();
      if (!looking && wait <= 0) look(paths);
      waits.push(looking ? GLANCE : wait);
    }
    return waits.length ? Math.min(...waits) : undefined;
  }

  function aheadOf(goal: Goal) {
    if (goal.ahead?.by !== (watch.acts ?? watch.node)) goal.ahead = undefined;
    return goal.ahead;
  }

  function drop(claims: Claims, key: string) {
    if (claims.holders.delete(key) && claims.top === key) claims.top = [...claims.holders.keys()].at(-1);
  }

  const opens = (goal: Goal) => local(goal) || (sight(goal) ? goal.lit ||= playing : playing && !goal.down);
  const same = (goal: Goal, old: unknown, value: Value) => sight(goal) ? old === value : Bun.deepEquals(old, value);

  function take(claims: Claims, goal: Goal, spot: Spot, value: Value | null, more: boolean) {
    const { holders } = claims, key = JSON.stringify(spot), own = local(goal), some = own || !Array.isArray(value) || value.length > 0;
    if (goal.kind === "kept") return true;
    if (more) {
      if (claims.broken) throw goal.fault;
      if (own) claims.last = undefined;
      return opens(goal) && (value as Message).length > 0;
    }
    if (!value) {
      drop(claims, key);
      return false;
    }
    if (!holders.has(key)) claims.top = key;
    holders.set(key, { spot, value: own ? null : value });
    if (claims.top !== key || !opens(goal) || same(goal, claims.last, value)) return false;
    Object.assign(claims, { last: value, broken: false });
    return some;
  }

  function pass(goal: Goal, value: Value | null, more: boolean) {
    const { key, name, kind, socket } = goal, messages = value as readonly Message[];
    if (local(goal)) {
      goal.waits = [...more ? goal.waits : [], [++orders, weigh(value)]];
      post("write", key, orders, value, more, kind === "kept");
    } else if (socket) {
      if (!tuned.has(name)) tune();
      post("send", name, messages, more);
    } else if (!sight(goal)) says.push([name, messages.map(message => [...message as Buffer]), more]);
  }

  function resend(goal: Goal) {
    const { value } = goal.holders.get(goal.top ?? "") ?? {};
    goal.last = value;
    if (Array.isArray(value) && value.length) pass(goal, value, false);
  }

  function commit(goal: Goal, spot: Spot, value: Value | null, more: boolean, mode: Mode, stamp: string, run?: Errand<Doer>) {
    const sends = take(goal, goal, spot, value, more), loose = mode === "rehearsal", entry = loose ? entryOf(goal, mode) : entries.get(goal.key);
    if (run?.job && run.cancelled) drop(goal, JSON.stringify(spot));
    goal.users.set(spot[0], run || watch.node?.step.spread.length ? Infinity : wall());
    goal.ahead = undefined;
    if (!sends) return false;
    if (entry && local(goal) && (stamp || goal.kind === "kept")) {
      const held = laid(entry.held, [[value as Buffer | null, more]]);
      if (stamp) {
        Object.assign(entry, { held, stamp });
        entry.lent.clear();
      } else change(entry, held, spot[0]);
      entry.loose = loose;
    }
    if (stamp) goal.stamp = stamp;
    if (!loose) pass(goal, value, more);
    return true;
  }

  const crowded = (goal?: Goal) => !!goal && goal.waits.reduce((size, [, more]) => size + more, 0) > MOST;

  function put(spot: Spot, source: Source, value: Value | null, more: boolean, mode: Mode, run?: Errand<Doer>) {
    const { name, kind } = source, key = keyOf(source), own = local(source), silent = mode !== "live" && !own || mode === "rehearsal" && kind !== "kept";
    let goal = goals.get(key);
    if (silent || !goal && !value && kind !== "kept") return false;
    if (!goal) {
      goals.set(key, goal = { ...source, key, holders: new Map(), users: new Map(), waits: [], fault: null });
      if (!own) fresh.add("to " + name);
    }
    known.add(spot[0]);
    if (own && crowded(goal)) throw `The disk is too slow for all of this: ${name}`;
    const { node, acts } = watch, to = goal;
    if (!node?.draft?.notes) return commit(goal, spot, value, more, mode, "", run) && isOpen(goal);
    const ahead = aheadOf(goal) ?? (goal.ahead = { by: acts ?? node, acts: [], holders: new Map(goal.holders), top: goal.top, last: goal.last, broken: goal.broken });
    const sends = take(ahead, goal, spot, value, more), stamp = acts && own ? String(++orders) : "";
    if (sends && stamp) ahead.acts.push({ stamp, piece: [value as Buffer | null, more] });
    note(() => { commit(to, spot, value, more, mode, stamp, run); });
    return name.startsWith(SCREEN) ? !!value && isOpen(goal) : sends;
  }

  const isOpen = ({ name, open }: Goal) => !name.startsWith(SCREEN) || !!open;

  function release(prefix: Spot, stays?: (item: unknown) => boolean) {
    const gone = (spot: Spot) => under(spot, prefix) && !(stays && (spot.length === prefix.length || stays(spot[prefix.length])));
    for (const goal of goals.values()) for (const [key, { spot }] of goal.holders) if (gone(spot)) {
      drop(goal, key);
      if (!goal.holders.values().some(({ spot: [id] }) => id === spot[0])) goal.users.delete(spot[0]);
      if (sight(goal)) api.news();
    }
    for (const { piles } of entries.values()) for (const [key, { spot }] of piles) if (spot && gone(spot)) piles.delete(key);
  }

  function stay(prefix: Spot, count: number, ids: ArrayLike<unknown> | null) {
    const all = ids && new Set(Array.from(ids));
    release(prefix, item => all ? all.has(item) : Number(item) < count);
  }

  function leave(id: string) {
    release([id]);
    saw(id);
    begun(id);
    over(id);
    for (const [path, { ids }] of taken) if (ids.delete(id) && !ids.size) taken.delete(path);
    for (const { users } of goals.values()) users.delete(id);
    known.delete(id);
  }

  function begun(id: string) {
    for (const { kind, users } of goals.values()) if (kind !== "kept") users.delete(id);
    for (const load of loads.values()) load.waits = load.waits.filter(wait => wait.id !== id);
  }

  function over(id: string, number?: number) {
    for (const { address, size, refused, ids, waits } of loads.values()) {
      if (!ids.has(id) || ids.get(id) === number && (refused || waits.some(wait => wait.id === id))) continue;
      ids.delete(id);
      if (ids.size) continue;
      loads.delete(address);
      if (size === undefined) post("drop", address);
    }
  }

  function took(id: string, name: string, path: string) {
    const { ids } = taken.get(path) ?? { ids: new Set<string>() };
    known.add(id);
    taken.set(path, { name, ids: ids.add(id) });
  }

  const here = (items?: Trail): Spot => {
    const [id = watch.node?.id ?? "", ...trail] = place() ?? [];
    return [id, ...items ?? trail];
  };

  function keep(name: string, value?: unknown) {
    const source = labelled(name);
    if (value === undefined) {
      took(here()[0], name, source.name);
      return open(source);
    }
    put(here(), source, packed(value), false, api.mode());
    return value;
  }

  const amount = (size?: number | null) => size == null ? "" : ` (${Math.max(1, Math.round(size / 1e6))} MB)`;
  const missing = ({ name }: Pick<Load, "name">, size?: number | null) => `${name}${amount(size)} is not on this computer yet. Open the project and let Gemma load it.`;

  function download(address: string) {
    const from = origin(address), { label, path } = from;
    if (watch.node) fail("download", "only an async execute can load a file");
    took("", label, path);
    return cached(path) ? Promise.resolve(path) : Promise.reject(missing(from));
  }

  function fetchFor(id: string, address: string, { job, mode, number }: Errand<Doer>, answer: (told: Told) => void) {
    const from = origin(address), { label, path } = from;
    took(id, label, path);
    if (cached(path)) return answer({ path });
    const load = loads.get(address) ?? { ...from, ids: new Map<string, number>(), waits: [] };
    load.ids.set(id, number);
    if (mode === "rehearsal") {
      loads.set(address, Object.assign(load, { size: null, refused: true }));
      return answer({ fault: missing(from) });
    }
    load.waits.push({ id, asks: !!job, answer });
    if (load.size !== undefined) return decide(load);
    if (!loads.has(address)) post("fetch", address, path, answerTo(address).name, LARGE);
    loads.set(address, load);
  }

  function decide(load: Load) {
    const { name, size, refused, waits } = load;
    load.waits = waits.filter(({ asks }) => asks && !refused);
    for (const { asks, answer } of waits) if (refused || !asks) answer({ fault: asks ? `${name}${amount(size)} was not loaded` : missing(load, size) });
  }

  function fetched(address: string, result: Fetched) {
    const load = loads.get(address);
    if (!load) return;
    if ("size" in result) return decide(Object.assign(load, result));
    loads.delete(address);
    for (const { answer } of load.waits) answer(result);
  }

  function allow(address: string, yes: boolean) {
    const load = loads.get(address);
    if (!load || load.size === undefined || load.refused && !yes) return;
    const { ids, path, size, refused } = load;
    const answer = answerTo(address), key = keyOf(answer);
    put(here(), answer, Buffer.from(yes ? "yes" : "no"), false, "live");
    stand(() => goals.get(key)?.waits.length);
    load.refused = !yes;
    if (!yes) return decide(load);
    load.size = undefined;
    post("fetch", address, path, "", size ?? Infinity);
    if (refused) ids.keys().forEach(again);
  }

  function pileOf(entry: Entry, spot: Spot, mode: Mode): Held {
    const { held, kind, piles } = entry, { value } = held, key = JSON.stringify(spot), pile = piles.get(key);
    if (!line(entry)) return held;
    if (mode !== "live") return stands(entry);
    if (!pile || !value) {
      piles.set(key, { spot, list: [], size: 0, wheel: 0 });
      return held;
    }
    const { full, list, wheel } = pile;
    Object.assign(pile, { list: [], size: 0, wheel: 0, full: false });
    if (full) return { fault: tooMuch(entry) };
    return { value: kind === "news" ? list : wheel ? { ...value, wheel } : value };
  }

  function tried(work: () => boolean): Receipt {
    try {
      return { value: work() };
    } catch (error) {
      return { fault: String(error) };
    }
  }

  function hear(thread: Thread, run: Errand<Doer> | undefined, { asks, by, items = [] }: Reply) {
    if (!asks) return;
    const { id } = thread, spot: Spot = [id, ...items], waits = "reads" in asks || "before" in asks || "writes" in asks;
    const answer = (told: Receipt) => {
      if (waits) thread.tell({ answer: told });
      return true;
    };
    function attempt(): boolean {
      if (!asks || !run || run.number !== by || thread.run !== run || run.job && run.cancelled && !run.heeds) return answer({});
      const { mode } = run;
      function register(key: string, stamp: string) {
        run?.reads.set(key, stamp);
        if (run) run.seen = wall();
        saw(id, [...reads.get(id) ?? [], [key, stamp]], opened.get(id));
      }
      if ("reads" in asks) {
        const entry = entryOf(asks.reads, mode);
        if (mode !== "live" && entry.loading && !entry.stamp) return false;
        if (mode === "live") register(entry.key, entry.stamp);
        return answer({ held: pileOf(entry, spot, mode), stamp: entry.stamp });
      }
      if ("before" in asks) {
        const goal = goals.get(asks.before), entry = entries.get(asks.before), acts = goal && aheadOf(goal)?.acts;
        if (acts?.length) return answer({ pieces: acts.map(({ piece }) => piece), stamp: acts.at(-1)?.stamp });
        if (entry?.loose && mode === "rehearsal") return answer({ pieces: [[entry.held.value as Buffer | null, false]], stamp: entry.stamp });
        return !goal?.waits.length && answer({});
      }
      if ("writes" in asks) {
        const [source, value, more] = asks.writes;
        if (local(source) && crowded(goals.get(keyOf(source)))) return false;
        run.wrote = wall();
        return answer(tried(() => put(spot, source, owned(value) as Value | null, more, mode, run)));
      }
      if ("saw" in asks) register(...asks.saw);
      else if ("took" in asks) took(id, ...asks.took);
      else if ("loads" in asks) fetchFor(id, asks.loads, run, told => thread.tell({ loaded: [asks.loads, told] }));
      else if ("stays" in asks) stay(spot, ...asks.stays);
      else if ("lost" in asks) release(spot);
      else run.heeds = true;
      return true;
    }
    if (!attempt()) later.push(attempt);
  }

  function flush(ranAt: RanAt) {
    for (const id of known) if (id && ranAt(id) === undefined) leave(id);
    if (moves) refs = new Set(reads.values().flatMap(files => files.keys()));
    moves = false;
    for (const [key, entry] of entries) {
      const { piles, loading, asked } = entry;
      for (const [own, { spot }] of piles) if (spot && !reads.get(spot[0])?.has(key)) piles.delete(own);
      if (refs.has(key)) entry.asked = wall();
      else if (!loading && wall() - asked >= HELD) entries.delete(key);
    }
    for (const [key, { holders, users, waits, broken }] of goals) {
      for (const [id, used] of users) if ((ranAt(id) ?? Infinity) > used) users.delete(id);
      if (holders.size || users.size || waits.length) continue;
      if (broken) post("forget", key);
      goals.delete(key);
    }
  }

  function came(news: Iterable<News>) {
    for (const [name, value, trouble] of news) {
      const entry = entries.get(name), goal = name.startsWith("to ") && goals.get(name.slice(3));
      if (goal) {
        const { down } = goal;
        Object.assign(goal, { fault: trouble ?? null, open: value === true, down: !!trouble });
        if (down && !trouble && playing && !sight(goal)) resend(goal);
        api.news();
      }
      if (!entry) continue;
      if (entry.kind === "list") {
        change(entry, { value: still(value) });
        continue;
      }
      if (trouble || value !== null) entry.trouble = trouble ?? undefined;
      if (trouble) quit(entry);
      else if (value !== null) receive(entry, entry.queue ??= { list: [], size: 0, wheel: 0 }, value);
    }
  }

  function receive(entry: Entry, queue: Pile, value: unknown) {
    const { list } = queue, last = list.at(-1);
    if (entry.kind === "state") {
      const next = still(value);
      if (last !== undefined && passes(list.length > 1 ? list.at(-2) : entry.held.value, last, next)) list[list.length - 1] = still(joined(last, next));
      else if (!pour(queue, [next])) Object.assign(queue, { list: [next], full: false });
    } else if (value !== true && !pour(queue, [typeof value === "string" ? value : bufferOf(Uint8Array.from(value as Uint8Array))])) {
      queue.full = false;
      entry.trouble = tooMuch(entry);
    }
  }

  function quit(entry: Entry) {
    const { queue, trouble } = entry;
    if (queue?.list.length) return;
    Object.assign(entry, { queue: undefined, trouble: undefined });
    change(entry, { fault: trouble });
  }

  const joined = (old: unknown, value: unknown) => turnedBy(old) ? { ...value as Shape, wheel: turnedBy(old) + turnedBy(value) } : value;
  const stirs = ({ kind, queue, held, trouble }: Entry) => !!trouble || !!queue && (queue.list.length > 0 || (kind === "news" ? held.value !== NONE : turnedBy(held.value) !== 0));

  function pressed(value: unknown) {
    if (Array.isArray(value)) return new Set<unknown>(value);
    const { down, buttons = [{ pressed: !!down }] } = (value ?? {}) as Shape;
    return new Set<unknown>(buttons.flatMap(({ pressed }, i) => pressed ? [i] : []));
  }

  function passes(...states: readonly [shown: unknown, now: unknown, next: unknown]) {
    const [shown, now, next] = states.map(pressed);
    return shown.symmetricDifference(now).isSubsetOf(shown.symmetricDifference(next));
  }

  function due({ kind, held, queue }: Entry) {
    const { list = [] } = queue ?? {};
    if (kind === "state") return list.length ? list.shift() : still({ ...held.value as Shape, wheel: 0 });
    if (queue) queue.size = 0;
    return list.length ? Object.freeze(list.splice(0)) : NONE;
  }

  function turn(tick: number) {
    const woken = new Set<string>();
    gather();
    if (tick !== turned) for (const entry of entries.values().filter(stirs)) {
      if (entry.trouble) {
        quit(entry);
        if (!entry.queue) continue;
      }
      const value = due(entry);
      if (entry.kind === "state" && Bun.deepEquals(value, entry.held.value)) continue;
      for (const id of renew(entry, { value })) woken.add(id);
    }
    turned = tick;
    return woken;
  }

  function reset() {
    for (const goal of goals.values()) {
      if (goal.broken) post("forget", goal.key);
      goal.holders.clear();
      goal.users.clear();
      Object.assign(goal, { top: undefined, last: undefined, ahead: undefined, broken: false, fault: local(goal) ? null : goal.fault });
    }
    for (const [key, entry] of entries) {
      if (entry.loose) entries.delete(key);
      if (entry.kind === "news" && entry.queue) Object.assign(entry, { queue: { list: [], size: 0, wheel: 0 }, held: { value: NONE } });
    }
    turned = undefined;
  }

  const outside: Outside = {
    read: (address: string) => open(parse(address, "read")) as never, keep: keep as Outside["keep"], download, fits, saw, heed() {}, within: (_, __, work) => work(),
    write(address, value) {
      const { more, ...source } = parse(address, "write"), cargo = cast(source, value), mode = api.mode();
      if (!watch.node?.draft) fail("write", "only execute can write");
      if (sight(source) && mode === "live") useDevice();
      return put(here(), source, cargo, more, mode);
    },
    stays(items, count, ids) {
      const spot = here(items);
      if (known.has(spot[0])) note(() => stay(spot, count, ids));
    },
    lost(items) {
      const spot = here(items);
      if (known.has(spot[0])) note(() => release(spot));
    },
  };

  return {
    outside, mode: api.mode, hear, allow, came, turn, poll, flush, begun, over, saw, leave, moved, outdated, drain, gather, reset,
    lost: (id: string) => release([id]),
    stampsOf: (id: string) => [...reads.get(id) ?? []].map(([key, stamp]) => [key, fits(key, stamp) ? stamp : null] as const),
    refresh() {
      drain();
      for (const entry of entries.values()) if (local(entry) && !entry.loose) reload(entry);
    },
    stirs: () => entries.values().some(stirs),
    perform(plays: boolean) {
      const begins = plays && !playing;
      playing = plays;
      tune();
      if (begins) for (const goal of goals.values()) if (opens(goal) && line(goal)) resend(goal);
      return says.length > 0;
    },
    said: () => says.splice(0),
    lines() {
      const controls: string[] = [];
      tune(controls);
      const news = [...fresh], now = controls.join("\n");
      if (now === told && !news.length) return undefined;
      told = now;
      fresh.clear();
      return { controls, fresh: news };
    },
    waits(id: string) {
      const asked = loads.values().filter(({ waits }) => waits.some(wait => wait.id === id)).toArray();
      return asked.length > 0 && asked.every(({ size, refused }) => size !== undefined && !refused);
    },
    working,
    clear() {
      drain();
      reset();
      for (const known of [entries, goals, reads, opened, taken, seen]) known.clear();
      known.clear();
      moves = true;
    },
    move(place: (path: string) => string) {
      for (const map of [entries, goals, seen, taken] as readonly Map<string, unknown>[]) for (const [key, value] of [...map]) {
        map.delete(key);
        map.set(place(key), value);
      }
      for (const entry of entries.values()) Object.assign(entry, { key: place(entry.key) });
      for (const goal of goals.values()) Object.assign(goal, { key: place(goal.key) });
      for (const [id, files] of reads) saw(id, files.entries().map(([key, stamp]) => [place(key), key === place(key) ? stamp : MOVED]), opened.get(id));
    },
    news() {
      const news = new Set(touched);
      touched.clear();
      return news;
    },
    busy: () => entries.values().filter(({ loading, stamp }) => loading && !stamp).toArray().length + goals.values().filter(({ waits }) => waits.length).toArray().length + later.length,
    fault: (id: string) => goals.values().filter(({ users }) => users.has(id)).map(({ name, fault }) => fault ?? trouble(name)).find(Boolean) ?? undefined,
    cameras: () => goals.values().filter(goal => goal.name.startsWith(CAMERA) && isShown(goal)).map(({ name }) => name).toArray(),
    holds: () => goals.values().filter(sight).flatMap(({ holders }) => holders.values().map(({ value }) => value as Picture)).toArray(),
    shown(name: string): Shown | undefined {
      const goal = goals.get(name);
      return goal && isShown(goal) ? { image: goal.holders.get(goal.top ?? "")?.value as Picture } : undefined;
    },
    asked: () => loads.values().filter(({ size, ids }) => size !== undefined && ids.size).map(({ address, name, from, label, size, ids, refused }) => ({ address, name, from, label, size, nodes: [...ids.keys()], refused: !!refused })).toArray(),
    taken(plan: Plan) {
      const files = new Map<string, readonly [string, string, number]>(), read = new Map<string, [string, string, string]>();
      for (const [id, { def, kind }] of plan) {
        const title = def.title ?? kind;
        for (const { file, size } of def.assets) files.set(file, [`${title} (${basename(file)})`, file, size]);
        for (const name of opened.get(id) ?? []) read.set(name, [title, api.resolve(name), digest(name)]);
      }
      for (const [file, { name }] of taken) {
        const size = statSync(file, { throwIfNoEntry: false })?.size;
        if (size !== undefined) files.set(file, [name, file, size]);
      }
      return { kept: [...files.values()], read: [...read.values()] };
    },
    async settled() { for (gather(); pending(); gather()) await Bun.sleep(1); },
    close() {
      drain();
      const goal = goals.values().find(goal => local(goal) && goal.fault), [id = ""] = goal?.users.keys() ?? [], { fault } = goal ?? {};
      if (goal) goal.fault = null;
      return fault ? { id, fault } : undefined;
    },
  };
  function isShown(goal: Goal) { return sight(goal) && !!goal.lit && !!goal.top; }
};
