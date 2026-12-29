import { cached, digest } from "../libraries/core/transfer.ts";
import { fileFault, type MidiClock, type ServiceCall, type ServiceReply } from "../libraries/core/internal.ts";
import type { Picture, Sound } from "../libraries/core/index.ts";
import audio from "./audio.ts";
import { LIMIT, NETWORKS, Visitors, type Turn } from "./visitors.ts";
import type { Plate } from "./porch.ts";
import type { Held, Message, Piece, Raw, Source, Value } from "./schemes.ts";
import type { Active, Asks, Draft, Doer, Errand, Fault, Given, Media, Mode, Office, Outside, Plan, Radio, RanAt, Receipt, Reply, Schemes, Shared, Shown, Spot, Step, Thread, Told, Trail, Values } from "./types.ts";

type News = readonly [control: string, value: unknown, trouble?: string | null];
interface Shape { readonly buttons?: readonly (string | { readonly pressed: boolean })[]; readonly wheel?: number }
interface Seen { readonly stamp: string; at: number; readonly since: number; readonly first: number }
type Page = Omit<Plate, "id">;
interface Pile { next?: number; missed?: number; readonly spot?: Spot; list: unknown[]; size: number; full?: boolean }
interface Entry extends Source {
  clock?: MidiClock | null;
  every?: Map<string, number>;
  readonly key: string; held: Held; stamp: string; disk: string; from: number; asked: number; loading: boolean; loose?: boolean; tries: number; tags?: Record<string, string>; queue?: Pile; trouble?: string; anew?: boolean; connection?: number; pages?: Map<string, Page>; listening?: boolean; visitors?: Visitors;
  readonly lent: Map<string, { readonly from: Held; readonly value: unknown }>; readonly piles: Map<string, Pile>;
}
interface Ahead { readonly by: object | null; readonly acts: { readonly stamp: string; readonly piece: Piece }[]; last?: Value | null; broken?: boolean }
interface Write {
  readonly order: number; readonly size: number; readonly spot: Spot; readonly exact: boolean; readonly by?: Thread;
}
interface Midi { readonly sender: string; readonly index: number; readonly message: Buffer; readonly raw?: string }
interface Goal extends Source { last?: Value | null; raw?: Map<string, Buffer>; broken?: boolean; writer?: string; pending?: Set<string>; reported?: boolean; readonly key: string; waits: Write[]; failed?: Set<string>; ahead?: Ahead; stamp?: string; disk?: string; fault: string | null; lit?: boolean; open?: boolean; down?: boolean }
interface Loaded { readonly charset?: string; readonly status?: number; readonly large?: number; readonly bytes?: Uint8Array | null; readonly tags?: Record<string, string> }
type Fetched = Told | { readonly size: number | null; readonly refused: boolean };
interface Load extends ReturnType<Schemes["origin"]> { size?: number | null; refused?: boolean; readonly ids: Map<string, number>; waits: { readonly id: string; readonly asks: boolean; answer(told: Told): void }[] }
type Ushered = readonly ["door", name: string, id: number, listening: boolean, trouble: string | undefined] | readonly ["visitor", name: string, id: number, turn: Turn];
type Done =
  | readonly ["wrote", key: string, first: number, last: number] | readonly ["written", key: string, first: number, order: number, stamp: string, trouble: Fault | null, broken: boolean] | readonly ["loaded", address: string, answer: Loaded] | readonly ["line", name: string, id: number, value: unknown, trouble?: string | null] | readonly ["fetched", address: string, answer: Fetched];
interface Surroundings extends Pick<Shared, "closing">, Pick<Given, "clocks" | "inputs" | "disk" | "office" | "resolve" | "watch" | "troubleOf">, Pick<Values, "fail">, Pick<Media, "pack" | "unpack"> {
  readonly radio: Radio;
  readonly schemes: Schemes;
  announce(id: string): void;
  again(id: string): void; mode(): Mode; news(): void; note(act: () => void): void; place(): Spot | undefined; monitor(id: string): string | undefined; readonly eyes: ReturnType<Given["make"]["live"]>; trouble(address: string): string | null | undefined; useDevice(): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { closing, schemes, radio, clocks: { wall }, disk, office, watch, again, note, place, eyes, trouble, useDevice } = api, fail: Values["fail"] = api.fail;
  const samples = audio(api.clocks, radio, !!api.inputs, api.news);
  const { parse, cast, still, shaped, refused, laid, lent, packed, labelled, origin, answerTo, keyOf, weigh, line, local, sight } = schemes;
  const { promises, readdirSync, readFileSync, statSync } = process.getBuiltinModule("node:fs");
  const { basename, dirname } = process.getBuiltinModule("node:path"), { hostname } = process.getBuiltinModule("node:os");
  const ROUND = 1000, SETTLED = 100, RESTLESS = 2000, GLANCE = 20, BATCH = 64, HELD = 3000, PATIENCE = 500, SOON = 5000, LATER = 600_000, LARGE = 1e7, MOST = 64e6, MOVED = "moved";
  const SCREEN = "screen:", CAMERA = "camera:", NONE: readonly unknown[] = Object.freeze([]);

  const seen = new Map<string, Seen>(), entries = new Map<string, Entry>(), goals = new Map<string, Goal>(), reads = new Map<string, Map<string, string>>(), known = new Set<string>(), refs = new Set<string>();
  const captures = new Map<string, Set<string>>(), displays = new Map<string, Set<string>>(), speakers = new Set<string>();
  const serves = () => reads.values().some(files => files.keys().some(key => key.startsWith("server:")));
  const presents = () => displays.size > 0 || speakers.size > 0 || serves();
  const opened = new Map<string, Iterable<string>>(), touched = new Set<string>(), fresh = new Set<string>(), taken = new Map<string, { readonly name: string; readonly ids: Set<string> }>(), loads = new Map<string, Load>();
  interface Tuned { readonly id: number; turns: number }
  let tuned = new Map<string, Tuned>(), looking = false, looked = -Infinity, desk: Office | undefined, porch: Office | undefined, plated = "", main = "127.0.0.1", orders = 0, moves = false, later: (() => boolean)[] = [];
  let says: (readonly [address: string, messages: readonly (readonly number[])[], more: boolean])[] = [], told: string | undefined, home: string | undefined, playing = false, turned: number | undefined;

  let density = 1;
  const sent = new Set<string>();
  const post = (...order: Parameters<Office["post"]>) => (desk ??= office()).post(...order);
  const usher = (...order: Parameters<Office["post"]>) => (porch ??= office("porch")).post(...order);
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

  const outdated = (files?: ReadonlyMap<string, string>) => files?.entries().some(([key, stamp]) => !fits(key, stamp)) ?? false;

  function moved(id: string, from: number, files: Iterable<readonly [path: string, stamp: string]> = reads.get(id) ?? [], item?: Active) {
    if (api.mode() !== "live") return outdated(reads.get(id));
    for (const [key, stamp] of files) {
      if (stamp === MOVED) return true;
      if (samples.is(key)) { if (samples.stamp() !== stamp) return true; continue; }
      if (radio.is(key)) { if (!radio.fits(key, stamp, item)) return true; continue; }
      const entry = entries.get(key), goal = goals.get(key), own = goal?.kind === "kept" && goal.writer === id && seen.get(key)?.stamp === goal.disk;
      if (entry && (entry.loose || !local(entry)) ? entry.stamp !== stamp : !own && differs(key, stamp, from)) return true;
    }
    return false;
  }

  function fits(key: string, stamp: string) {
    if (samples.is(key)) return samples.stamp() === stamp;
    if (radio.is(key)) return radio.fits(key, stamp);
    const goal = goals.get(key), entry = entries.get(key), act = goal && aheadOf(goal)?.acts.at(-1);
    if (act) return stamp === act.stamp;
    if (stamp === entry?.stamp) return true;
    if (entry && !local(entry)) return false;
    const now = disk.stamp(key);
    return stamp === now || !!goal && stamp === goal.stamp && now === goal.disk;
  }

  function device(uses: Map<string, Set<string>>, id: string, name: string) {
    known.add(id);
    let names = uses.get(id);
    if (!names) uses.set(id, names = new Set());
    names.add(name);
  }

  function saw(id: string, files?: Iterable<readonly [path: string, stamp: string]>, paths?: Iterable<string>, draft = watch.node?.draft) {
    if (!files && !reads.has(id)) {
      samples.saw(id, undefined, draft);
      return;
    }
    known.add(id);
    moves = true;
    if (files) reads.set(id, files instanceof Map ? files : new Map(files));
    else reads.delete(id);
    samples.saw(id, reads.get(id), draft);
    radio.forget(([owner], name) => owner === id && !reads.get(id)?.has(name));
    if (paths) {
      opened.set(id, paths);
      disk.opened?.(id, paths);
    } else opened.delete(id);
  }

  const readersOf = (key: string) => reads.entries().filter(([, files]) => files.has(key)).map(([id]) => id);

  function pour(pile: Pile, items: readonly unknown[], size = items.reduce<number>((size, item) => size + weigh(item), 0)) {
    pile.size += size;
    for (const item of items) pile.list.push(item);
    if (pile.size > MOST) Object.assign(pile, { list: [], size: 0, full: true });
    return !pile.full;
  }

  const tooMuch = ({ name, socket }: Source) => `More came from ${socket ? new URL(name).host : name} than Gemma could keep`;
  const turnedBy = (value: unknown) => (value as Shape | null | undefined)?.wheel ?? 0;

  function renew(entry: Entry, held: Held) {
    const { kind, lent, piles } = entry, { value } = held;
    Object.assign(entry, { held, stamp: String(++orders) });
    lent.clear();
    for (const pile of piles.values()) if (kind === "news") pour(pile, value as readonly unknown[] ?? []);
    else if (kind === "state") queueState(pile, value);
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
    Object.assign(entry, { disk: schemes.readStamp(kind, held, now), from: wall() });
    change(entry, held);
  }

  const writing = (entry: Entry) => entry.kind === "kept" && goals.get(entry.key)?.waits.length;

  async function load(entry: Entry) {
    const { key, name, kind, stamp, tags } = entry, start = wall();
    entry.loading = true;
    if (kind === "web") {
      try { post("load", name, { "user-agent": "Gemma", ...tags }); }
      catch (error) {
        entry.loading = false;
        change(entry, { fault: String(error) });
      }
      return;
    }
    for (;;) {
      const from = wall(), before = await disk.look(key);
      let held: Held;
      try {
        held = shaped(kind, kind === "folder" ? await promises.readdir(key, { withFileTypes: true }) : await promises.readFile(key) as Raw);
      } catch (error) { held = refused(entry, error); }
      const after = await disk.look(key), read = schemes.readStamp(kind, held, before), elapsed = wall() - start;
      if (entry.stamp !== stamp || writing(entry)) break;
      if (before === after && read === before || elapsed >= RESTLESS) {
        Object.assign(entry, { disk: read, from });
        change(entry, held);
        break;
      }
      await Bun.sleep(read === before ? GLANCE : Math.min(ROUND, GLANCE + elapsed));
    }
    entry.loading = false;
  }

  function loaded(entry: Entry, { status = 0, large, bytes, charset, tags = entry.tags }: Loaded) {
    const { name, host } = origin(entry.name), whole = !large && (bytes || status === 304), { held, tries } = entry;
    const trouble = large ? `${name} is larger than ${large} MB` : status ? `${host} doesn't give ${name} (${status})` : `${host} can't be reached`;
    Object.assign(entry, { from: wall(), loading: false, tags: [404, 410].includes(status) ? undefined : status === 304 ? entry.tags : tags, tries: whole ? 0 : tries + 1 });
    if (bytes && whole) change(entry, { value: bufferOf(bytes), charset });
    else if (held.value && ![404, 410].includes(status)) change(entry, { value: held.value, charset: held.charset, issue: whole ? undefined : trouble });
    else change(entry, { fault: trouble });
  }

  function entryOf(source: Source, mode: Mode) {
    const key = keyOf(source);
    let entry = entries.get(key);
    if (!entry) {
      entries.set(key, entry = { ...source, key, held: { value: null }, stamp: "", disk: "", from: wall(), asked: 0, loading: false, tries: 0, lent: new Map(), piles: new Map() });
      if (line(source)) fresh.add(source.name);
      if (api.inputs?.has(key)) {
        const value = api.inputs.get(key);
        if (source.kind === "state") change(entry, { value: still(value) });
        else came([[key, value]]);
      }
    }
    entry.asked = wall();
    if (entry.loose && mode !== "rehearsal") Object.assign(entry, { loose: false, stamp: "" });
    if (entry.stamp || line(entry) || sight(entry)) return entry;
    if (mode !== "live" && local(entry)) reload(entry);
    else if (!entry.loading && !writing(entry)) load(entry);
    return entry;
  }

  const stands = ({ kind, held, socket }: Entry): Held => ({ value: socket || kind === "crowd" ? null : kind === "news" ? NONE : held.value ?? null });

  function admit(entry: Entry, { page, binding, name }: Source, id: string) {
    if (!page || !binding) return;
    const pages = entry.pages ??= new Map(), key = keyOf(page), was = pages.get(id);
    if (was && (was.page !== key || was.host !== binding.host)) {
      pages.delete(id);
      for (const other of pages.keys()) touched.add(other);
    }
    pages.set(id, { ...binding, page: key, stamp: disk.stamp(key), folder: page.kind === "folder" });
    const first = pages.values().next().value!;
    if (first.host !== binding.host) throw `Port ${binding.port} is in use`;
    if (first.page !== key) {
      const address = binding.host ? `server:${binding.host}:${binding.port}` : name;
      throw `Another node already shows ${basename(first.page)} at ${address}`;
    }
  }

  const tunedTo = new WeakMap<Step, { address: string; source: Source }>();
  function channel(name: string, spot: Spot, draft?: Draft, item?: Active) {
    const air = radio.read(name, spot, item);
    if (draft?.required) {
      const failure = name === "channel:" ? radio.released.values().find(one => one.fault) : radio.released.get(name);
      if (failure?.fault) {
        while (draft.outer) draft = draft.outer;
        draft.dependency ??= { by: failure.id, message: failure.fault };
        draft.fault ??= failure.fault;
        throw failure.fault;
      }
    }
    return air;
  }

  function read(address: string) {
    const { node } = watch, id = node?.id ?? "", last = node && tunedTo.get(node.step);
    const source = last && last.address === address ? last.source : parse(address, id, "read");
    if (source.kind !== "channel") return open(source);
    if (node && source !== last?.source) tunedTo.set(node.step, { address, source });
    const { value, key, stamp } = channel(source.name, here(), node?.draft);
    if (node?.draft) schemes.observed(node.draft, source, key, stamp);
    return value;
  }

  function open(source: Source) {
    const { node } = watch, now = api.mode(), mode = node || now !== "live" ? now : "exact", live = mode === "live", id = node?.id ?? "";
    if (source.kind === "sound") {
      if (!live || !node?.clock || !node.draft) return null;
      useDevice();
      api.clocks.note();
      schemes.observed(node.draft, source, source.name, samples.stamp());
      if (!playing || !node.draft.ticking) return null;
      return samples.read(source.name, node.draft.scope, node.clock);
    }
    if (source.kind === "crowd" && api.inputs) return null;
    if (source.page) open(source.page);
    if (source.kind === "list" && !source.name.startsWith(NETWORKS) && live) useDevice();
    const entry = entryOf(source, mode), goal = goals.get(entry.key), acts = !live && goal && aheadOf(goal)?.acts || [];
    if (sight(source)) {
      if (node?.draft) {
        device(captures, id, source.name);
        schemes.observed(node.draft, source, entry.key, entry.stamp);
      }
      return eyes.show(eyes.frame(source.name, !live, id));
    }
    if (!live) stand(() => !entry.stamp && entry.loading);
    if (entry.kind === "kept" && !entry.stamp) throw { message: "Gemma still reads what was kept", passing: "late" } satisfies Fault;
    const held = live || !line(entry) ? laid(entry.held, acts.map(({ piece }) => piece)) : stands(entry), old = entry.lent.get(id);
    if (node?.draft) schemes.observed(node.draft, source, entry.key, acts.at(-1)?.stamp ?? entry.stamp);
    if (live) admit(entry, source, id);
    if (held.fault !== undefined) throw held.fault;
    if (old?.from === held) return old.value;
    const value = live && entry.kind === "crowd" ? pileOf(entry, here(), mode).held?.value : lent(source, held.value);
    entry.lent.set(id, { from: held, value });
    return value;
  }

  function unwritten(error: Fault & { readonly code?: string }, name: string) {
    const { code = "" } = error;
    if (code === "ENOENT") return `There is no such folder: ${dirname(name)}`;
    if (["EACCES", "EPERM", "EROFS"].includes(code)) return `Gemma may not write this file: ${name}`;
    return ["ENOSPC", "EDQUOT"].includes(code) ? `The disk is full: ${name}` : fileFault(error, name);
  }

  const failures: [string, string][] = [];
  function wrote(key: string, first: number, order: number) {
    const goal = goals.get(key);
    if (!goal) return;
    for (const write of goal.waits) if (write.order >= first && write.order <= order && write.size > weigh(null)) {
      closing.wrote(goal);
      if (write.by) closing.wrote(write.by);
      break;
    }
  }

  function written(key: string, first: number, order: number, stamp: string, trouble: Fault | null, broken: boolean) {
    const goal = goals.get(key), entry = entries.get(key);
    if (!goal?.waits.some(write => write.order === order)) return;
    const { fault, label, name, kind } = goal;
    const error = trouble && unwritten(trouble, label ?? name);
    if (error && closing.has(goal)) console.error(error.includes(label ?? name) ? error : (label ?? name) + ": " + error);
    goal.failed = error ? new Set() : undefined;
    for (const write of goal.waits) if (write.order >= first && write.order <= order) {
      if (error) {
        const [id] = write.spot;
        if (write.exact && !goal.failed!.has(id)) failures.push([id, error]);
        goal.failed!.add(id);
      }
    }
    Object.assign(goal, { waits: goal.waits.filter(write => write.order > order), disk: stamp, broken, fault: error });
    if (!goal.waits.length) closing.done(goal);
    if (trouble) goal.last = undefined;
    if (entry && (kind === "kept" || entry.stamp === goal.stamp)) entry.disk = trouble ? "" : stamp;
    if (goal.fault !== fault) api.news();
  }

  function gather() {
    for (const done of desk?.news<Done>() ?? []) {
      const [what, name] = done;
      if (what === "wrote") wrote(name, done[2], done[3]);
      else if (what === "written") written(name, done[2], done[3], done[4], done[5], done[6]);
      else if (what === "fetched") fetched(name, done[2]);
      else if (what === "loaded") {
        const entry = entries.get(name);
        if (entry) loaded(entry, done[2]);
      } else {
        const [, , id, value, trouble] = done, line = tuned.get(name);
        if (line?.id !== id) continue;
        if (trouble || value === true) line.turns++;
        came([[name, value, trouble]]);
        if (value !== null && value !== true) post("heard", name, weigh(value));
        if (trouble || value === true) came([["to " + name, null, trouble]]);
      }
    }
    for (const [what, name, id, value, more] of porch?.news<Ushered>() ?? []) {
      const entry = entries.get(name);
      if (entry?.asked === undefined || doors.get(name)?.id !== id) continue;
      if (what === "visitor") (entry.queue ??= { list: [], size: 0 }).list.push(value);
      else Object.assign(entry, { listening: value, trouble: more, anew: !more });
    }
    later = later.filter(act => !act());
    for (const goal of goals.values()) if (goal.waits.length && closing.expired(goal)) {
      const message = "Gemma stopped waiting after ten seconds without a write";
      written(goal.key, 0, goal.waits.at(-1)!.order, "", { message }, true);
      post("forget", goal.key);
    }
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
  function finishing() {
    for (const goal of goals.values()) if (goal.waits.length) closing.start(goal, goal.label ?? goal.name);
  }
  function drain() {
    finishing();
    stand(pending);
  }

  let doors = new Map<string, Plate>();
  function plate(controls?: string[]) {
    const plates = new Map<string, Plate>();
    if (playing) for (const { name, pages } of entries.values()) {
      const page = pages?.values().next().value;
      if (!page) continue;
      const before = doors.get(name);
      plates.set(name, { ...page, id: before && before.host === page.host ? before.id : ++orders });
      if (!page.host) controls?.push(NETWORKS + page.port);
    }
    const now = plates.size ? JSON.stringify([...plates]) : "";
    if (now === plated) return;
    plated = now;
    const last = doors;
    doors = plates;
    for (const [name, { id }] of last) {
      const entry = entries.get(name);
      if (entry && plates.get(name)?.id !== id) shut(entry);
    }
    usher("open", plates);
    for (const [name, { id }] of plates) if (last.get(name)?.id !== id) {
      const goal = goals.get(name);
      if (goal) resend(goal);
    }
  }

  function shut(entry: Entry) {
    entry.piles.clear();
    Object.assign(entry, { listening: false, visitors: undefined, queue: undefined, trouble: undefined, anew: true, held: { value: null } });
    entry.lent.clear();
  }

  function tune(controls?: string[]) {
    plate(controls);
    const names = new Set<string>();
    const add = ({ name, socket, kind }: Source, to = "") => {
      if (kind === "crowd") return;
      if (!socket) controls?.push(to + name);
      else if (playing) names.add(name);
    };
    for (const entry of entries.values()) if (line(entry)) add(entry);
    for (const goal of goals.values()) if (line(goal) || goal.name.startsWith(SCREEN) && isShown(goal) && !manual(goal)) add(goal, "to ");
    if (names.size === tuned.size && names.isSubsetOf(tuned)) return;
    tuned = new Map(Array.from(names, name => [name, tuned.get(name) ?? { id: ++orders, turns: 0 }]));
    post("listen", new Map(tuned.entries().map(([name, { id }]) => [name, id])));
  }

  function track() {
    if (moves) {
      refs.clear();
      for (const files of reads.values()) for (const key of files.keys()) if (!radio.is(key) && !samples.is(key)) refs.add(key);
      moves = false;
    }
  }

  const requests = new Map<string, ServiceReply & { address: string; stop?: AbortController }>();
  function cancelRequests() {
    for (const call of requests.values()) call.stop?.abort();
    requests.clear();
  }

  function request(address: string, prepare?: () => ServiceCall): ServiceReply {
    const node = watch.node, draft = node?.draft, idle = { text: null, waiting: false, error: null };
    if (!node || !draft || api.inputs || draft.film || node.clock?.look !== undefined || api.mode() !== "live") return idle;
    const { id } = node, old = requests.get(id), current = old?.address === address ? old : undefined;
    const sending = draft.ticking && prepare && (playing || draft.play !== undefined);
    if (current && !sending) return current;
    const saved = labelled(JSON.stringify(["Request", api.resolve("."), id, address]));
    let prior: unknown;
    if (!current && address) {
      const key = keyOf(saved);
      if (entries.has(key) || goals.has(key) || disk.stamp(key)) prior = open(saved);
      else schemes.observed(draft, saved, key, "");
    }
    const text = current?.text ?? (typeof prior === "string" ? prior : null);
    if (!sending) return { ...idle, text };
    if (node.step.spread.length) return { text, waiting: false, error: "Send one request at a time." };
    const failed = (error: unknown) => ({ text, waiting: false, error: typeof error === "string" ? error : "The request failed." });
    let send: ServiceCall;
    try { send = prepare(); }
    catch (error) {
      if (api.troubleOf(error).passing) throw error;
      const reply = failed(error);
      note(() => {
        old?.stop?.abort();
        requests.set(id, { ...reply, address });
      });
      return reply;
    }
    const stop = new AbortController(), call = { address, text, waiting: true, error: null, stop };
    const finish = (reply: ServiceReply) => {
      if (requests.get(id) !== call) return;
      if (!reply.error) {
        try { put([id], saved, packed(reply.text), false, "live"); }
        catch { reply = { ...reply, error: "The reply couldn't be saved on this computer." }; }
      }
      requests.set(id, { ...reply, address });
      again(id);
    };
    note(() => {
      old?.stop?.abort();
      requests.set(id, call);
      send(stop.signal).then(
        text => finish({ text, waiting: false, error: null }),
        error => finish(failed(error)),
      );
    });
    return call;
  }

  function poll() {
    gather();
    tune();
    track();
    const paths = new Set(refs.values().filter(key => !entries.has(key))), waits = working() ? [GLANCE] : [];
    if (requests.values().some(call => call.waiting)) waits.push(GLANCE);
    for (const entry of entries.values()) {
      const { key, disk, from, kind, loading, loose, tries } = entry;
      if (kind === "web") {
        let every = LATER;
        for (const [id, interval] of entry.every ?? []) {
          if (!reads.get(id)?.has(key)) entry.every?.delete(id);
          else every = Math.min(every, interval);
        }
        const wait = loading ? GLANCE : from + (tries ? Math.min(LATER, SOON * 2 ** (tries - 1)) : every) - wall();
        if (wait <= 0) load(entry);
        waits.push(Math.max(GLANCE, wait));
      }
      if (!local(entry) || loose || writing(entry)) continue;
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
    if (goal.ahead?.by !== watch.node) goal.ahead = undefined;
    return goal.ahead;
  }

  const opens = (goal: Goal) => local(goal) || (sight(goal) ? goal.lit ||= playing : playing && (!goal.down || !!goal.own || goal.name.startsWith("clock:")));
  function pass(goal: Goal, value: Value | null, more: boolean, spot?: Spot, mode?: Mode, by?: Errand<Doer>) {
    const { key, name, kind, socket } = goal, messages = value as readonly Message[];
    if (local(goal) && spot) {
      const writes = by?.item && (by.item.writes ??= { file: name });
      if (writes && by?.thread && by.item) {
        writes.file = goal.label ?? name;
        const files = by.thread.files ??= new Map(), owned = files.get(by.item.key) ?? new Set();
        files.set(by.item.key, owned.add(writes.file));
      }
      if (by?.thread && closing.has(by.thread)) {
        closing.start(goal, goal.label ?? name);
        closing.start(by.thread, goal.label ?? name);
      } else if (mode === "exact") closing.start(goal, goal.label ?? name);
      goal.waits.push({ order: ++orders, size: weigh(value), spot, exact: mode === "exact", by: by?.thread });
      post("write", key, orders, value, more, kind === "kept");
    } else if (socket) {
      if (!tuned.has(name)) tune();
      post("send", name, tuned.get(name), messages, more);
    } else if (kind === "crowd") {
      const [server, visitor] = name.split("/");
      const plate = doors.get(server);
      if (plate && (!messages[1] || plate.host === messages[1])) usher("tell", server, messages[0], visitor ? Number(visitor) : undefined);
    } else if (!sight(goal)) says.push([name, messages.map(message => [...message as Buffer]), more]);
  }

  const owns = (spot: Spot, by?: Spot) => !!by && by.length === spot.length && under(by, spot);
  const midi = (goal: Goal) => goal.name.startsWith("midi:");
  const changes = new Set<Goal>();
  function control([status, index]: Buffer) {
    const kind = status >> 4;
    return (kind === 8 ? status + 16 : status) * 128 + (kind >= 13 ? 0 : index);
  }

  function event(goal: Goal, id: string, value: Value) {
    (goal.pending ??= new Set()).add(id);
    goal.reported = false;
    pass(goal, value, true);
  }

  function play(goal: Goal, spot: Spot, messages: readonly Buffer[] | null, more: boolean, run?: Errand<Doer>) {
    const group = goal.key + "\0", held = new Set<string>(), open = opens(goal), sender = JSON.stringify(spot);
    const append = (message: Buffer, keep?: (other: Buffer) => boolean, holds = false) => {
      if (open) note(() => {
        event(goal, spot[0], [message]);
        if (keep) {
          const last = ((goal.last ?? []) as readonly Buffer[]).filter(keep);
          if (holds) last.push(message);
          goal.last = last;
          changes.add(goal);
        }
      });
    };
    let changed = false, part = 0;
    function release(keep: (key: string, held: Midi) => boolean) {
      radio.release((by, key, value) => key.startsWith(group) && owns(spot, by) && !keep(key, value as Midi), () => { changed = true; });
    }
    for (const [index, message] of (messages ?? []).entries()) {
      const [status, pitch, velocity] = message, kind = status >> 4;
      if (message.length === 3 && kind === 11 && (pitch === 120 || pitch === 123)) {
        const on = status - 32;
        release((_, { raw, message: [other, key] }) => !!raw || other !== on && !(other === status && key === 64));
        if (more) append(message, ([other]) => other !== on);
      } else if (message.length === (kind === 13 ? 2 : 3) && (kind === 8 || kind === 9 || kind === 11 && pitch < 120 || kind === 13 || kind === 14)) {
        const number = control(message), key = group + number;
        const ends = kind === 8 || kind === 9 && !velocity;
        if (!ends) held.add(key);
        if (radio.claim(key, spot, ends ? null : { sender, index, message }, run)) changed = true;
        if (more) append(message, other => control(other) !== number, !ends);
      } else if (more) {
        append(message);
      } else {
        const raw = group + "raw" + sender + ":" + part++;
        held.add(raw);
        if (radio.claim(raw, spot, { sender, index, message, raw }, run)) changed = true;
      }
    }
    if (!messages?.length || !more && held.size) release(key => held.has(key));
    if (changed) note(() => changes.add(goal));
    return !!messages?.length && (more || changed) && open;
  }

  function heldMidi(goal: Goal) {
    const held = radio.claims(goal.key).map(group => radio.top(group)!.value as Midi);
    const writers = Map.groupBy(held, part => part.sender);
    return [...writers.values()].flatMap(parts => parts.sort((a, b) => a.index - b.index));
  }

  function reconcile(goal: Goal, force: boolean) {
    const sent = force ? [] : (goal.last ?? []) as readonly Buffer[];
    const before = new Map(sent.map(message => [control(message), message]));
    const now = heldMidi(goal), raw = new Map<string, Buffer>();
    const keys = new Set(now.filter(part => !part.raw).map(part => control(part.message))), out: Buffer[] = [], held: Buffer[] = [];
    for (const [key, [status, pitch, velocity]] of before) if (!keys.has(key)) {
      if (status >> 4 === 9) out.push(Buffer.from([status - 16, pitch, 0]));
      if (status >> 4 === 11 && pitch === 64 && velocity >= 64) out.push(Buffer.from([status, pitch, 0]));
    }
    for (const { message, raw: key } of now) {
      if (key) {
        raw.set(key, message);
        if (force || !Bun.deepEquals(goal.raw?.get(key), message)) out.push(message);
      } else {
        held.push(message);
        const last = before.get(control(message));
        if (!last || message[0] >> 4 !== 9 && !Bun.deepEquals(last, message)) out.push(message);
      }
    }
    goal.last = held;
    goal.raw = raw;
    if (out.length) pass(goal, out, true);
  }

  function resend(goal: Goal, force = true) {
    if (sight(goal)) return api.news();
    if (!opens(goal)) return;
    if (midi(goal)) return reconcile(goal, force);
    const value = radio.winner(goal.key)?.value as Value | undefined;
    if (!force && Bun.deepEquals(value, goal.last)) return;
    goal.last = value;
    if (Array.isArray(value) && value.length) pass(goal, value, false);
  }

  function changed(key: string) {
    const goal = goals.get(key.split("\0")[0]);
    if (!goal || local(goal)) return;
    if (midi(goal)) note(() => changes.add(goal));
    else note(() => resend(goal, false));
  }

  function commit(goal: Goal, spot: Spot, value: Value | null, more: boolean, mode: Mode, stamp: string, run?: Errand<Doer>) {
    const loose = mode === "rehearsal", entry = loose ? entryOf(goal, mode) : entries.get(goal.key);
    goal.ahead = undefined;
    if (local(goal)) {
      goal.writer = spot[0];
      goal.last = more ? undefined : value;
      if (!more) goal.broken = false;
    }
    if (entry && local(goal) && (stamp || goal.kind === "kept")) {
      const held = laid(entry.held, [[value as Buffer | null, more]]);
      if (stamp) {
        Object.assign(entry, { held, stamp });
        entry.lent.clear();
      } else change(entry, held, spot[0]);
      entry.loose = loose;
    }
    if (stamp) goal.stamp = stamp;
    if (!loose && !local(goal) && more) event(goal, spot[0], value!);
    else if (!loose) pass(goal, value, more, spot, mode, run);
    if (goal.socket || goal.kind === "crowd" || goal.name.startsWith("udp:")) sent.add(spot[0]);
  }

  const crowded = (goal?: Goal) => !!goal && goal.waits.reduce((size, write) => size + write.size, 0) > MOST;

  const ownOf = (source: Source, spot: Spot): Source => ({ ...source, name: source.name + Bun.randomUUIDv5(JSON.stringify([hostname(), home ??= api.resolve("."), ...spot]), "url") });
  function put(spot: Spot, source: Source, value: Value | null, more: boolean, mode: Mode, run?: Errand<Doer>) {
    const draft = run?.draft ?? watch.node?.draft, { own: apart } = source;
    if (apart) source = ownOf(source, spot);
    if (source.kind === "sound") {
      known.add(spot[0]);
      speakers.add(spot[0]);
      if (mode !== "live" || !draft?.ticking || !playing && !api.inputs) return false;
      return samples.write(source.name, spot, value as Sound | null, more, draft, run, source.pair);
    }
    if (sight(source)) device(displays, spot[0], source.name);
    if (draft?.ticking === false && source.kind !== "kept" && !manual(source, spot[0])) {
      draft.timed ||= 1;
      return false;
    }
    if (more && value && "length" in value && !value.length) return false;
    const { name, kind } = source, key = keyOf(source), own = local(source);
    if (mode !== "live" && !own) return false;
    if (kind === "crowd") {
      const [server, visitor] = name.split("/"), entry = entries.get(server), host = source.binding?.host;
      if (host && doors.has(server) && host !== doors.get(server)?.host || visitor && !entry?.visitors?.connected.has(+visitor)) return false;
    }
    let goal = goals.get(key);
    if (!goal) {
      if (value === null && kind !== "kept") return false;
      goals.set(key, goal = { ...source, key, waits: [], fault: null });
      if (!own) fresh.add("to " + name);
    }
    known.add(spot[0]);
    if (midi(goal)) return play(goal, spot, value as readonly Buffer[] | null, more, run);
    if (kind !== "kept" && (value === null || !more)) {
      const won = radio.claim(key, spot, value === null ? null : own ? true : value, run);
      if (won && !own) changed(key);
      if (value === null) return false;
      if (!own) {
        const sends = opens(goal) && won && (kind !== "crowd" || !!entries.get(name)?.listening);
        if (sends && apart) note(() => { sent.add(spot[0]); });
        return name.startsWith(SCREEN) ? isOpen(goal) : sends;
      }
      if (!owns(spot, radio.winner(key)?.spot)) return false;
    }
    const { node } = watch, to = goal;
    const ahead = run ? undefined : node?.draft?.notes && (aheadOf(goal) ?? (goal.ahead = { by: node, acts: [], last: goal.last, broken: goal.broken }));
    const state = ahead ?? goal;
    if (more) {
      if (state.broken) throw goal.fault;
      if (!opens(goal)) return false;
      if (own) state.last = undefined;
    } else if (kind !== "kept") {
      if (Bun.deepEquals(state.last, value)) return false;
      Object.assign(state, { last: value, broken: false });
    }
    if (own && crowded(goal)) throw `The disk is too slow for all of this: ${name}`;
    const stamp = mode !== "live" && own ? String(++orders) : "";
    if (stamp) ahead?.acts.push({ stamp, piece: [value as Buffer | null, more] });
    if (run) commit(to, spot, value, more, mode, stamp, run);
    else note(() => commit(to, spot, value, more, mode, stamp));
    return opens(goal);
  }

  const isOpen = ({ name, open }: Goal) => !name.startsWith(SCREEN) || !!open;

  function release(prefix: Spot, stays?: (item: unknown) => boolean) {
    const gone = (spot: Spot) => under(spot, prefix) && !(stays && (spot.length === prefix.length || stays(spot[prefix.length])));
    samples.release(gone);
    radio.forget(gone);
    radio.release(gone, changed);
    for (const { piles } of entries.values()) for (const [key, { spot }] of piles) if (spot && gone(spot)) piles.delete(key);
  }

  function lost(spot: Spot, fault?: string, mode = api.mode()) {
    if (mode === "exact") radio.fail(spot, fault);
    release(spot);
  }

  function stay(prefix: Spot, count: number, ids: ArrayLike<unknown> | null) {
    const all = ids && new Set(Array.from(ids));
    release(prefix, item => all ? all.has(item) : Number(item) < count);
  }

  function notes(id: string) {
    const held: [string, Spot, number[]][] = [];
    for (const goal of goals.values()) if (midi(goal)) {
      for (const group of radio.claims(goal.key)) for (const { spot, value } of group.values()) {
        const { message, raw } = value as Midi;
        if (spot[0] === id && !raw) held.push([goal.name, spot, [...message]]);
      }
    }
    return held;
  }

  function passNotes(id: string) {
    for (const [key, spot, message] of notes(id)) {
      const goal = goals.get(key)!;
      const index = control(Buffer.from(message));
      radio.claim(key + "\0" + index, spot, null);
      goal.last = ((goal.last ?? []) as readonly Buffer[]).filter(m => control(m) !== index);
    }
  }

  const inherited = new Set<Goal>();

  function takeNotes(id: string, held: ReturnType<typeof notes>) {
    for (const [key, spot, bytes] of held) {
      if (!key.startsWith("midi:") || spot[0] !== id || !Array.isArray(bytes) || bytes.length > 3) continue;
      const source = parse(key, id, "write", "live");
      if (!source || source.name !== key) continue;
      let goal = goals.get(key);
      if (!goal) {
        goals.set(key, goal = { ...source, key, waits: [], fault: null });
        fresh.add("to " + key);
      }
      if (!playing) inherited.add(goal);
      const message = Buffer.from(bytes);
      radio.claim(key + "\0" + control(message), spot, { message, sender: JSON.stringify(spot), index: 0 });
      goal.last = heldMidi(goal).filter(part => !part.raw).map(part => part.message);
      known.add(id);
    }
  }

  function leave(id: string) {
    requests.get(id)?.stop?.abort();
    requests.delete(id);
    samples.leave(id);
    radio.leave(id);
    release([id]);
    saw(id);
    begun(id);
    over(id);
    for (const [path, { ids }] of taken) if (ids.delete(id) && !ids.size) taken.delete(path);
    for (const goal of goals.values()) {
      goal.pending?.delete(id);
      if (goal.writer === id) goal.writer = undefined;
    }
    captures.delete(id);
    displays.delete(id);
    speakers.delete(id);
    known.delete(id);
  }

  function begun(id: string) {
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

  function fetchFor(id: string, address: string, { film, mode, number }: Errand<Doer>, answer: (told: Told) => void) {
    const from = origin(address), { label, path } = from;
    took(id, label, path);
    if (cached(path)) return answer({ path });
    const load = loads.get(address) ?? { ...from, ids: new Map<string, number>(), waits: [] };
    load.ids.set(id, number);
    if (mode === "rehearsal") {
      loads.set(address, Object.assign(load, { size: null, refused: true }));
      return answer({ fault: missing(from) });
    }
    load.waits.push({ id, asks: !film, answer });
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
    finishing();
    stand(() => goals.get(key)?.waits.length);
    load.refused = !yes;
    if (!yes) return decide(load);
    load.size = undefined;
    post("fetch", address, path, "", size ?? Infinity);
    if (refused) ids.keys().forEach(again);
  }

  function pileOf(entry: Entry, spot: Spot, mode: Mode): Receipt {
    const { held, kind, piles, stamp } = entry;
    if (!line(entry) || mode !== "live") return { held: line(entry) ? stands(entry) : held, stamp };
    const key = JSON.stringify(spot), pile = piles.get(key);
    if (kind === "crowd" && entry.visitors && typeof held.value === "string") {
      const cursor = pile ?? { spot, list: [], size: 0 };
      if (!pile) piles.set(key, cursor);
      return { held: { value: entry.visitors.read(cursor, held.value, wall()) }, stamp };
    }
    if (!pile || held.fault) {
      piles.set(key, { spot, list: [], size: 0, next: 0 });
      return { held, stamp };
    }
    const { full, list } = pile;
    if (kind === "state" && list.length && !full) {
      const value = list.shift();
      pile.size -= weigh(value);
      return { held: { value }, stamp: list.length ? "queued" : stamp };
    }
    Object.assign(pile, { list: [], size: 0, full: false });
    if (full) return { held: { fault: tooMuch(entry) }, stamp };
    return { held: kind === "news" ? { value: list } : held, stamp };
  }

  function tried(work: () => boolean): Receipt {
    try {
      return { value: work() };
    } catch (error) {
      return { fault: String(error) };
    }
  }

  const waitsFor = (asks: Asks) => "send" in asks || "reads" in asks || "before" in asks || "writes" in asks || "lost" in asks || "stays" in asks;

  function hear(thread: Thread, run: Errand<Doer> | undefined, { asks, by, items = [] }: Reply) {
    if (!asks) return;
    const { id } = thread, spot: Spot = [id, ...items], waits = waitsFor(asks);
    const answer = (told: Receipt) => {
      if (waits) thread.tell({ answer: told });
      return true;
    };
    function attempt(): boolean {
      if (!asks || !run || run.number !== by || thread.run !== run || run.item?.expired) return answer({});
      const { mode } = run;
      function register(key: string, stamp: string) {
        run?.reads.set(key, stamp);
        run?.item?.files.set(key, stamp);
        if (run) run.seen = wall();
        saw(id, [...reads.get(id) ?? [], [key, stamp]], opened.get(id), run?.draft);
      }
      if ("send" in asks) {
        known.add(id);
        const { send, packet } = asks;
        return answer(tried(() => {
          const { value } = api.unpack(packet);
          if (!sight(send)) return radio.write(send.name, spot, value, run);
          if (mode === "live") useDevice();
          return put(spot, send, value as Picture | null, false, mode, run);
        }));
      }
      if ("reads" in asks) {
        const source = asks.reads;
        if (source.kind === "sound") {
          if (mode !== "live") return answer({ held: { value: null } });
          const key = source.name, stamp = samples.stamp();
          run.draft.timed = 2;
          useDevice();
          register(key, stamp);
          try {
            const value = playing && run.draft.ticking ? samples.read(key, run.draft.scope, run.clock) : null;
            return answer({ key, stamp, held: { value } });
          } catch (error) { return answer({ key, stamp, held: { fault: String(error) } }); }
        }
        if (source.kind === "channel" || sight(source)) {
          if (sight(source)) device(captures, id, source.name);
          try {
            const air = source.kind === "channel" ? channel(source.name, spot, run.draft, run.item) : undefined;
            const { key, stamp } = air ?? entryOf(source, mode);
            register(key, stamp);
            const data = air ? air.value : eyes.frame(source.name, mode !== "live", id);
            const { value, media } = api.pack(data, { sends: true });
            return answer({ key, stamp, packet: { value, media } });
          } catch (error) { return answer({ fault: String(error) }); }
        }
        const entry = entryOf(asks.reads, mode);
        if (entry.kind === "web" && mode === "live") {
          if (asks.every) (entry.every ??= new Map()).set(id, Math.max(1, asks.every) * 1000);
          if (run.again && !entry.loading && wall() - entry.from >= ROUND) load(entry);
        }
        if (mode !== "live" && entry.loading && !entry.stamp) return false;
        if (mode === "live" && entry.kind === "crowd") {
          register(entry.key, entry.stamp);
          try { admit(entry, asks.reads, id); } catch (error) { return answer({ held: { fault: String(error) }, stamp: entry.stamp }); }
        }
        const receipt = pileOf(entry, spot, mode);
        if (mode === "live" && entry.kind !== "crowd") register(entry.key, receipt.stamp!);
        return answer(receipt);
      }
      if ("before" in asks) {
        try {
          const key = keyOf(asks.before), goal = goals.get(key), entry = entries.get(key), acts = goal && aheadOf(goal)?.acts;
          if (acts?.length) return answer({ key, pieces: acts.map(({ piece }) => piece), stamp: acts.at(-1)?.stamp });
          if (entry?.loose && mode === "rehearsal") return answer({ key, pieces: [[entry.held.value as Buffer | null, false]], stamp: entry.stamp });
          return !goal?.waits.length && answer({ key });
        } catch (error) { return answer({ fault: String(error) }); }
      }
      if ("writes" in asks) {
        const [source, value, more] = asks.writes;
        if (local(source) && crowded(goals.get(keyOf(source)))) return false;
        return answer(tried(() => put(spot, source, owned(value) as Value | null, more, mode, run)));
      }
      if ("saw" in asks) register(...asks.saw);
      else if ("took" in asks) took(id, ...asks.took);
      else if ("loads" in asks) fetchFor(id, asks.loads, run, told => thread.tell({ loaded: [asks.loads, told] }));
      else if ("accept" in asks) radio.accept(run);
      else if ("lost" in asks || "stays" in asks) {
        if (!run.cancelled && !run.closing) {
          if ("stays" in asks) stay(spot, ...asks.stays);
          else lost(spot, asks.lost ?? undefined, mode);
        }
        return answer({});
      }
      return true;
    }
    const visit = () => radio.within(run?.draft.scope, attempt);
    if (!visit()) later.push(visit);
  }

  function flush(ranAt: RanAt) {
    for (const id of known) if (id && ranAt(id) === undefined) leave(id);
    track();
    for (const [key, entry] of entries) {
      const { piles, loading, asked } = entry;
      for (const [own, { spot }] of piles) if (spot && !reads.get(spot[0])?.has(key)) piles.delete(own);
      if (refs.has(key)) entry.asked = wall();
      else if (!loading && (entry.socket || entry.kind === "list" && (key.startsWith("lights:") || key.startsWith("clock:")) || entry.kind === "crowd" || wall() - asked >= HELD)) entries.delete(key);
      if (entry.pages) {
        const first = entry.pages.keys().next().value;
        for (const id of entry.pages.keys()) if (!reads.get(id)?.has(key)) entry.pages.delete(id);
        if (!entry.pages.size) {
          for (const group of radio.claims(key)) for (const { spot } of group.values()) radio.claim(key, spot, null);
        } else if (first !== entry.pages.keys().next().value) for (const id of entry.pages.keys()) touched.add(id);
      }
    }
    for (const goal of changes) resend(goal, false);
    changes.clear();
    for (const [key, goal] of goals) {
      const { waits, broken, pending, writer } = goal;
      if (says.some(([name]) => name === key)) continue;
      if (pending?.size && goal.fault && !goal.reported) {
        goal.reported = true;
        continue;
      }
      goal.pending = undefined;
      if (radio.claims(key).length || waits.length || writer && (goal.kind === "kept" || goal.fault)) continue;
      if (broken) post("forget", key);
      goals.delete(key);
    }
  }

  function clockFor(id: string) {
    const name = reads.get(id)?.keys().find(key => key.startsWith("clock:"));
    return name ? entries.get(name)?.clock : undefined;
  }

  function* writers(goal: Goal) {
    if (goal.writer) yield goal.writer;
    if (goal.failed) yield* goal.failed;
    if (goal.pending) yield* goal.pending;
    for (const group of radio.claims(goal.key)) for (const { spot } of group.values()) yield spot[0];
  }

  function came(news: Iterable<News>) {
    for (const [name, value, trouble] of news) {
      if (name.startsWith(NETWORKS)) {
        const address = (value as { address: string }[] | null)?.[0]?.address ?? "127.0.0.1";
        if (main !== address) for (const entry of entries.values()) if (entry.listening && !doors.get(entry.name)?.host) entry.anew = true;
        main = address;
      }
      const entry = entries.get(name), goal = name.startsWith("to ") && goals.get(name.slice(3));
      if (goal) {
        const { down, fault, open } = goal;
        Object.assign(goal, { fault: trouble ?? null, open: value === true, down: !!trouble });
        if (down && !trouble && playing && !sight(goal)) resend(goal);
        if (!goal.name.startsWith("clock:")) api.news();
        else if (fault !== goal.fault || open !== goal.open) for (const id of writers(goal)) api.announce(id);
      }
      if (!entry) continue;
      if (sight(entry)) {
        eyes.reopen(name);
        for (const id of renew(entry, {})) touched.add(id);
        continue;
      }
      if (entry.kind === "list" || entry.kind === "page") {
        if (name.startsWith("clock:")) {
          const sample = (value ?? { state: "Waiting", error: trouble }) as MidiClock;
          pour(entry.queue ??= { list: [], size: 0 }, [sample]);
          const { state, beats, duration, error } = sample;
          const clock = { state, beats, duration, error };
          if (sample.events?.length || !Bun.deepEquals(entry.clock, clock)) {
            entry.clock = clock;
            for (const id of readersOf(name)) api.announce(id);
          }
        } else if (name === "page:Area" && value) {
          const { density: scale = 1, ...area } = value as Record<string, number>;
          if (density !== scale) entry.stamp = "";
          density = scale;
          change(entry, { value: still(area) });
        } else change(entry, { value: still(value) });
        continue;
      }
      if (value === true && (entry.socket || entry.kind === "news" && !entry.anew && (entry.trouble || entry.held.fault))) {
        entry.piles.clear();
        Object.assign(entry, { queue: { list: [], size: 0 }, anew: true, connection: ++orders });
      }
      if (trouble || value !== null) entry.trouble = trouble ?? undefined;
      if (trouble) quit(entry);
      else if (value !== null) receive(entry, entry.queue ??= { list: [], size: 0 }, value);
    }
  }

  function receive(entry: Entry, queue: Pile, value: unknown) {
    if (entry.kind === "state") queueState(queue, still(value), entry.held.value);
    else if (value !== true && !pour(queue, [typeof value === "string" ? value : bufferOf(Uint8Array.from(value as Uint8Array))])) {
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

  function stirs({ kind, queue, held, trouble, anew, visitors }: Entry) {
    if (anew || trouble || queue?.list.length) return true;
    if (kind === "crowd") return !!visitors?.clear;
    if (!queue) return false;
    if (kind === "list") return !!(held.value as MidiClock | null)?.events?.length;
    return kind === "news" ? held.value !== NONE : turnedBy(held.value) !== 0;
  }

  function pressed(value: unknown) {
    if (Array.isArray(value)) return new Set<unknown>(value);
    const { buttons = [] } = (value ?? {}) as Shape;
    return new Set(buttons.flatMap<string | number>((button, i) => typeof button === "string" ? [button] : button.pressed ? [i] : []));
  }

  function queueState(queue: Pile, value: unknown, shown?: unknown) {
    const { list, spot } = queue, last = list.at(-1), wheel = turnedBy(last);
    const same = (other: unknown) => !pressed(last).symmetricDifference(pressed(other)).size;
    if (last !== undefined && (same(value) && (!spot || !wheel && !turnedBy(value)) || !spot && !wheel && same(list.at(-2) ?? shown))) {
      list[list.length - 1] = wheel ? still({ ...value as Shape, wheel: wheel + turnedBy(value) }) : value;
    } else if (!pour(queue, [value]) && !spot) Object.assign(queue, { list: [value], full: false });
  }

  function due({ kind, held, queue }: Entry) {
    const { list = [] } = queue ?? {};
    if (kind === "state") {
      if (!list.length) return still({ ...held.value as Shape, wheel: 0 });
      const value = list.shift();
      if (queue) queue.size -= weigh(value);
      return value;
    }
    if (queue) queue.size = 0;
    if (kind === "list") {
      const samples = list.splice(0) as MidiClock[];
      const latest = samples.at(-1) ?? held.value as MidiClock;
      return still({ ...latest, events: samples.flatMap(sample => sample.events ?? []) });
    }
    return list.length ? Object.freeze(list.splice(0)) : NONE;
  }

  function turn(tick: number) {
    const woken = new Set<string>();
    gather();
    if (tick !== turned) for (const entry of entries.values().filter(stirs)) {
      if (entry.kind === "crowd" && !entry.trouble) {
        const { queue, listening, name } = entry, plate = doors.get(name);
        const visitors = entry.visitors ??= new Visitors();
        visitors.advance(queue?.list as Turn[] ?? []);
        if (queue && plate) usher("heard", name, plate.id, queue.list.length);
        entry.queue = undefined;
        entry.anew = false;
        const value = listening && plate ? `http://${plate.host ?? main}:${plate.port}` : null;
        for (const id of renew(entry, { value })) {
          api.announce(id);
          woken.add(id);
        }
        continue;
      }
      if (entry.anew) {
        entry.anew = false;
        if (entry.socket) {
          for (const id of renew(entry, { value: null })) woken.add(id);
          continue;
        }
      }
      if (entry.trouble) {
        quit(entry);
        if (!entry.queue) continue;
      }
      const value = due(entry);
      if (entry.kind === "state" && !turnedBy(value) && Bun.deepEquals(value, entry.held.value)) continue;
      for (const id of renew(entry, { value })) woken.add(id);
    }
    turned = tick;
    return woken;
  }

  function clearClock(entry: Entry) {
    entry.clock = null;
    entry.queue = undefined;
    change(entry, { value: null });
    for (const id of readersOf(entry.key)) api.announce(id);
  }

  function reset() {
    cancelRequests();
    samples.reset();
    radio.reset();
    changes.clear();
    for (const goal of goals.values()) {
      if (goal.broken) post("forget", goal.key);
      if (midi(goal) && opens(goal)) reconcile(goal, false);
      goal.pending = goal.writer = undefined;
      Object.assign(goal, { last: undefined, ahead: undefined, broken: false, fault: local(goal) ? null : goal.fault });
    }
    for (const [key, entry] of entries) {
      if (entry.loose) entries.delete(key);
      if (entry.kind === "list" && entry.queue) clearClock(entry);
      if (entry.kind === "news" && entry.queue) Object.assign(entry, { queue: { list: [], size: 0 }, held: { value: NONE } });
    }
    turned = undefined;
  }

  const outside: Outside = {
    read: read as Outside["read"], keep: keep as Outside["keep"], download, fits, saw, within: (_, __, work) => work(),
    speaker(device, block) {
      if (!watch.node?.draft) fail("Speaker", "only execute can play sound");
      const mode = api.mode(), source = api.schemes.speaker(device, watch.node.id, mode);
      put(here(), source, mode === "rehearsal" ? null : cast(source, block), true, mode);
    },
    write(address, value) {
      if (!watch.node?.draft) fail("write", "only execute can write");
      const mode = api.mode(), goal = parse(address, watch.node.id, "write", mode);
      if (!goal) return false;
      const { more, ...source } = goal;
      if (source.kind === "channel" || source.kind === "page") {
        const spot = here();
        known.add(spot[0]);
        return radio.write(source.name, spot, value);
      }
      const cargo = mode === "rehearsal" ? null : cast(source, value);
      if (sight(source) && mode === "live") useDevice();
      return put(here(), source, cargo, more, mode);
    },
    stays(items, count, ids) {
      const spot = here(items);
      if (known.has(spot[0])) stay(spot, count, ids);
    },
    lost(items, fault) {
      const spot = here(items);
      if (known.has(spot[0])) lost(spot, fault);
    },
  };

  return {
    senders: (id: string, required?: Map<string, string | undefined>) => radio.senders(reads.get(id), required),
    likely: (id: string, plan: Iterable<Step>) => radio.likely(reads.get(id), plan),
    changes: (files?: ReadonlyMap<string, string>) => files?.entries().some(([key, stamp]) => {
      const entry = entries.get(key);
      return radio.is(key) ? !radio.fits(key, stamp) : samples.is(key) || !!entry && !local(entry);
    }) ?? false,
    networks: (port: number) => open({ name: NETWORKS + port, kind: "list" }),
    sendClock(device: string, schedule: object | null) {
      if (api.mode() !== "live" || api.inputs || !watch.node?.draft || watch.node.draft.film) return;
      const goal = parse(device, watch.node.id, "write", "live");
      if (!goal?.name.startsWith("midi:")) return;
      const name = goal.name.replace(/^midi:/, "clock:");
      put(here(), { name, kind: "news" }, schedule && [Buffer.from(JSON.stringify(schedule))], false, "live");
    },
    midiClock(device: string) {
      if (api.mode() !== "live" || api.inputs || watch.node?.draft?.film) return null;
      api.clocks.note();
      const { name } = parse(device, watch.node?.id ?? "", "read");
      return name.startsWith("midi:") ? open({ name: name.replace(/^midi:/, "clock:"), kind: "list" }) : null;
    },
    lightLevels: (protocol: string, universe: number) => open({ name: `lights:${protocol}:${universe}`, kind: "list" }),
    clockFor, connection: (address: string) => entries.get(address)?.connection ?? 0,
    density: () => density, outside, radio, samples, mode: api.mode, request, cancelRequests,
    arrange: (steps: readonly Step[], tick: number) => radio.arrange(steps, tick, reads),
    subscriptions: (plan: Plan) => radio.subscriptions(plan, reads),
    hear, waitsFor, allow, came, turn, poll, flush, begun, over, saw, leave, notes, passNotes, takeNotes, moved, outdated, pending, gather, reset,
    lost: (id: string) => release([id]),
    stampsOf: (id: string) => [...reads.get(id) ?? []].map(([key, stamp]) => [key, fits(key, stamp) ? stamp : null] as const),
    refresh() {
      drain();
      for (const entry of entries.values()) if (local(entry) && !entry.loose) reload(entry);
    },
    stirs: () => entries.values().some(stirs) || reads.values().some(files => radio.stale(files)),
    perform(plays: boolean) {
      const begins = plays && !playing;
      playing = plays;
      if (!plays) {
        samples.reset();
        for (const entry of entries.values()) if (entry.kind === "list" && entry.queue) clearClock(entry);
      }
      if (begins) for (const entry of entries.values()) if (entry.socket) {
        entry.queue = entry.trouble = undefined;
        entry.anew = true;
      }
      tune();
      if (begins) {
        for (const goal of goals.values()) if (goal.kind !== "crowd" && opens(goal) && line(goal)) resend(goal, !inherited.has(goal));
        inherited.clear();
      }
      return says.length > 0;
    },
    said: () => says.splice(0),
    sent() { const ids = [...sent]; sent.clear(); return ids; },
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
      for (const known of [entries, goals, reads, opened, taken, seen, captures, displays, speakers]) known.clear();
      known.clear();
      plate();
      moves = true;
    },
    move(place: (path: string) => string) {
      if (!goals.values().some(({ key, own }) => own && radio.winner(key))) home = undefined;
      for (const { pages } of entries.values()) if (pages) for (const [id, page] of pages) pages.set(id, { ...page, page: place(page.page) });
      plate();
      radio.move(place);
      for (const [key, entry] of entries) if (local(entry) && key !== place(key)) entries.delete(key);
      for (const [key, goal] of [...goals]) if (local(goal) && key !== place(key)) {
        goals.delete(key);
        goals.set(place(key), Object.assign(goal, { key: place(key), last: undefined }));
      }
      for (const [id, files] of reads) if (files.keys().some(key => key !== place(key))) {
        saw(id, files.entries().map(([key, stamp]) => [place(key), key === place(key) ? stamp : MOVED]), opened.get(id));
        touched.add(id);
      }
    },
    changed(name: string) {
      const entry = entries.get(name);
      if (entry) entry.stamp = String(++orders);
    },
    news() {
      const news = new Set(touched);
      for (const [id, files] of reads) if (files.keys().some(key => !entries.has(key) && !radio.is(key)) && moved(id, 0)) news.add(id);
      touched.clear();
      return news;
    },
    busy: () => entries.values().filter(({ loading, stamp }) => loading && !stamp).toArray().length + goals.values().filter(({ waits }) => waits.length).toArray().length + later.length,
    fault(id: string) {
      for (const key of reads.get(id)?.keys() ?? []) {
        const entry = entries.get(key);
        if (entry?.kind === "crowd" && entry.piles.values().some(pile => pile.spot?.[0] === id && pile.missed !== undefined && wall() - pile.missed < 3000))
          return `More than ${LIMIT} messages arrived. The oldest were dropped.`;
      }
      const held = samples.fault(id) ?? clockFor(id)?.error;
      if (held) return held;
      for (const goal of goals.values()) {
        const fault = goal.fault ?? trouble(goal.name);
        if (fault && writers(goal).some(writer => writer === id)) return fault;
      }
    },
    sender, cameras: () => goals.values().filter(goal => goal.name.startsWith(CAMERA) && isShown(goal)).map(({ name }) => name).toArray(),
    shown(name: string): Shown | undefined {
      const goal = goals.get(name);
      return goal && isShown(goal) ? { image: radio.winner(goal.key)?.value as Picture } : undefined;
    },
    asked: () => loads.values().filter(({ size, ids }) => size !== undefined && ids.size).map(({ address, name, from, label, size, ids, refused }) => ({ address, name, from, label, size, nodes: [...ids.keys()], refused: !!refused })).toArray(),
    presents,
    taken(plan: Plan, only?: ReadonlySet<string>) {
      const files = new Map<string, readonly [string, string, number]>(), read = new Map<string, [string, string, string]>();
      for (const [id, { def, kind }] of plan) {
        if (only && !only.has(id)) continue;
        const title = def.title ?? kind;
        for (const { file, size } of def.assets) files.set(file, [`${title} (${basename(file)})`, file, size]);
        for (const name of opened.get(id) ?? []) read.set(name, [title, api.resolve(name), digest(name)]);
      }
      for (const [file, { name, ids }] of taken) {
        if (only && only.isDisjointFrom(ids)) continue;
        const size = statSync(file, { throwIfNoEntry: false })?.size;
        if (size !== undefined) files.set(file, [name, file, size]);
      }
      const names = (uses: Map<string, Set<string>>) => [...new Set(uses.values().flatMap(names => names))];
      return { serves: serves(), kept: [...files.values()], read: [...read.values()], captures: names(captures), displays: names(displays), presents: presents() };
    },
    closing, finishing,
    async settled() {
      finishing();
      for (gather(); pending(); gather()) {
        watch.beat();
        await Bun.sleep(1);
      }
    },
    close() {
      drain();
      return failures.splice(0);
    },
  };
  function sender(name: string) {
    const goal = goals.get(name);
    return goal && radio.winner(goal.key)?.spot[0];
  }
  function manual(goal: Source, id = sender(goal.name)) {
    const name = id && api.monitor(id);
    return name !== undefined && goal.name === SCREEN + name;
  }
  function isShown(goal: Goal) { return sight(goal) && !!radio.winner(goal.key) && (!!goal.lit || manual(goal)); }
};
