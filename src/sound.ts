import { fileName } from "../libraries/core/internal.ts";
import type { Sound, Table } from "../libraries/core/index.ts";
import type { Heard, SoundFile } from "../libraries/core/internal.ts";
import type { Fail, Played, RanAt, Reels, Spot } from "./types.ts";

type Level = number | null;
type Hear = (rate: number, block: Uint8Array) => unknown;
interface Rules { readonly fixed?: Table<string | readonly string[]>; readonly numbers: readonly string[] | null; readonly one?: boolean; readonly many?: boolean }
interface Fixed { readonly kind: string; file?: string; turn?: number; longest?: number; [name: string]: unknown }
interface Voice { readonly key: string; fixed: Fixed; sources: readonly Voice[]; numbers: readonly Level[]; readonly handle: Sound; loop?: boolean; number: number; fresh: boolean; changed: boolean; sent: readonly Level[] }
type Shape = Pick<Voice, "fixed" | "sources" | "numbers" | "loop">;
interface Tap { readonly voice: Voice; readonly ring: Float32Array; at: number; rate: number; readonly owners: Map<string, number>; heard?: Heard; users?: Map<object, Hear> }
interface Clip extends SoundFile { readonly error?: string; readonly whole?: boolean; readonly turn?: number }
interface Beat {
  readonly tick: number; readonly time: number; readonly afresh: boolean; set?: (readonly [voice: number, about: Fixed, numbers: readonly Level[]])[]; drop?: number[];
  heard?: Record<string, number[]>; tapped?: number[]; turn?: (readonly [voice: number, i: number, number: Level])[];
}

export default (api: Pick<Reels, "fail" | "freezeTree" | "resolve" | "wall" | "useDevice" | "note" | "need">) => {
  "use strict";
  const { freezeTree, resolve, wall, useDevice, note, need } = api, fail: Fail = api.fail;
  const kinds = {
    clip: { fixed: { file: "string" }, numbers: ["position"] },
    tone: { fixed: { tone: ["sine", "triangle", "saw", "square"] }, numbers: ["frequency"] },
    noise: { numbers: [] },
    input: { fixed: { device: "string" }, numbers: [] },
    mix: { many: true, numbers: null },
    product: { many: true, numbers: [] },
    filter: { fixed: { pass: ["low", "high", "band", "notch"] }, one: true, numbers: ["frequency", "resonance"] },
    echo: { one: true, numbers: ["time", "feedback"] },
    room: { one: true, numbers: ["size", "duration"] },
    pan: { one: true, numbers: ["position"] },
  };
  const rulesOf: Table<Rules | undefined> = kinds;
  const HELD = 1 << 13, KEPT = 3000;
  const inside = new WeakMap<object, Voice | null>(), voices = new Map<string, Voice>(), taps = new Map<Voice, Tap>();
  const files = new Map<string, Clip>(), users = new Map<string, Map<string, number>>(), asked = new Map<string, boolean>();
  const trail: (string | number)[] = [], turned = new Set<Voice>(), drafts = new Map<string, Voice>(), shapes = new Map<Voice, Shape>();
  let owner: string | undefined, count = 0, serial = 0, afresh = true;
  let playing = new Map<Voice, number>(), heard: (readonly [device: string, voice: Voice])[] = [], tapped: Voice[] = [], loose = false;

  const isSound = (value: unknown): value is Sound => inside.has(value as object);

  function fromCard(value: Sound) {
    inside.set(value, null);
    return Object.freeze(value);
  }

  function enter(id: string) {
    owner = id;
    if (trail.length) trail.length = 0;
    taking();
  }
  function spot(depth: number, place: string | number) {
    trail[depth] = place;
    if (trail.length > depth + 1) trail.length = depth + 1;
    return trail;
  }
  function begin() { count = 0; }
  function taking() {
    drafts.clear();
    shapes.clear();
  }
  const place = (): Spot | undefined => owner === undefined ? undefined : [owner, ...trail];

  function listOf(value: unknown, path: string): (Voice | null)[] {
    if (value === undefined) fail(path, "expected a sound");
    return (Array.isArray(value) ? value : [value]).map(sound => sound === null ? null : inside.get(sound) ?? fail(path, "expected a sound"));
  }

  function numberOf(value: unknown, path: string): Level {
    return value === null || typeof value === "number" && Number.isFinite(value) ? value : fail(path, "expected a finite number or null");
  }

  function open(path: unknown): Clip | null {
    if (typeof path !== "string" || !path.trim()) fail("openSound", "expected the path of a file");
    if (owner === undefined) fail("openSound", "only execute can open a sound, and not in the background");
    const file = resolve(fileName(path)), known = files.get(file), id = owner;
    need(() => {
      const by = users.get(file) ?? new Map<string, number>();
      users.set(file, by.set(id, wall()));
      if (!files.has(file)) asked.set(file, true);
    });
    if (known?.error) throw `${known.error}: ${path}`;
    return known ?? null;
  }

  function learn(news: Iterable<Clip & { readonly file: string }>) {
    const touched = new Set<string>();
    for (const { file, ...facts } of news) {
      const by = users.get(file);
      if (!by) continue;
      asked.delete(file);
      files.set(file, freezeTree(facts));
      for (const id of by.keys()) touched.add(id);
    }
    return touched;
  }

  function flush(ranAt: RanAt) {
    for (const [file, by] of users) {
      for (const [id, used] of by) {
        const ran = ranAt(id);
        if (ran === undefined || ran > used && wall() - used >= KEPT) by.delete(id);
      }
      if (by.size) continue;
      users.delete(file);
      files.delete(file);
      asked.set(file, false);
    }
  }

  function wants() {
    const paths = [...asked];
    asked.clear();
    return paths;
  }

  function move(place: (path: string) => string) {
    function rename<T>(known: Map<string, T>) {
      const entries = [...known];
      known.clear();
      for (const [file, value] of entries) known.set(place(file), value);
    }
    rename(files);
    rename(users);
    const paths = wants();
    for (const [file, wanted] of paths) asked.set(place(file), wanted);
    for (const { fixed } of voices.values()) if (fixed.file) fixed.file = place(fixed.file);
  }

  const follows = () => files.size > 0;

  const opening = () => users.keys().reduce((count, file) => count + (files.get(file)?.whole ? 0 : 1), 0);

  function create(kind: string, { from, levels, key: name, loop, ...rest }: { readonly from?: unknown; readonly levels?: unknown; readonly key?: unknown; readonly loop?: unknown; readonly [name: string]: unknown } = {}): Sound | null {
    if (owner === undefined) fail("sound", "only execute can make a sound, and not in the background");
    const rules = rulesOf[kind] ?? fail("sound", "unknown kind " + kind);
    if (kind === "input") useDevice();
    const path = "sound." + kind, fixed: Fixed = { kind };
    if (loop !== undefined && (kind !== "clip" || typeof loop !== "boolean")) fail(path + ".loop", "expected a boolean, and only for a clip");
    const shares = levels === undefined ? [] : kind === "mix" && Array.isArray(levels) ? levels : fail(path + ".levels", "expected a list, and only for a mix");
    if (name !== undefined && typeof name !== "string") fail(path + ".key", "expected a string");
    for (const [name, rule] of Object.entries(rules.fixed ?? {})) {
      const value = rest[name];
      if (typeof rule === "string" ? typeof value !== rule : !rule.some(word => word === value))
        fail(path + "." + name, "expected " + (typeof rule === "string" ? "a " + rule : rule.join(", ")));
      fixed[name] = value;
    }
    if (fixed.file !== undefined) {
      fixed.file = resolve(fileName(fixed.file));
      fixed.turn = files.get(fixed.file)?.turn ?? 0;
    }
    const given = rules.one || rules.many ? listOf(from, path + ".from") : [], sources = given.filter(source => source !== null);
    if (rules.one && sources.length !== 1) return null;
    const numbers = rules.numbers?.map(name => numberOf(rest[name], path + "." + name)) ??
      given.flatMap((source, i) => source ? [numberOf(shares[i] ?? 1, path + ".levels")] : []);
    for (const name of Object.keys(rest))
      if (!(name in fixed) && !rules.numbers?.includes(name)) fail(path, "unexpected " + name);

    const key = JSON.stringify([owner, trail, name ?? count++]);
    let voice = drafts.get(key) ?? voices.get(key);
    if (voice?.handle.sound !== kind) {
      voice = { key, fixed: { kind: "" }, sources: [], numbers: [], number: 0, fresh: true, changed: false, sent: [], handle: Object.freeze({ sound: kind, voice: key }) };
      inside.set(voice.handle, voice);
    }
    if (kind === "echo") {
      const longest = 2 ** Math.ceil(Math.log2(Math.max(1, numbers[0] ?? 0)));
      fixed.longest = Math.max(longest, (shapes.get(voice) ?? voice).fixed.longest ?? 0);
    }
    const shape = { fixed, sources, numbers, loop };
    drafts.set(key, voice);
    shapes.set(voice, shape);
    note(() => become(voice, shape));
    return voice.handle;
  }

  function become(voice: Voice, { fixed, sources, numbers, loop }: Shape) {
    voices.set(voice.key, voice);
    voice.fresh = true;
    const same = Object.keys(fixed).every(name => fixed[name] === voice.fixed[name]) &&
      sources.length === voice.sources.length && sources.every((source, i) => source === voice.sources[i]);
    if (!same) {
      Object.assign(voice, { fixed, sources, changed: true });
      loose = true;
    }
    Object.assign(voice, { numbers, loop });
    if (voice.number) turned.add(voice);
  }

  function describe(sound: Sound): object {
    const voice = inside.get(sound) ?? fail("describeSound", "expected a sound"), { fixed: { kind, turn: _, longest: __, ...about }, sources, numbers, loop } = shapes.get(voice) ?? voice;
    const rules = rulesOf[kind];
    return freezeTree({
      kind, ...about,
      ...rules?.numbers ? Object.fromEntries(rules.numbers.map((name, i) => [name, numbers[i]])) : { levels: numbers },
      ...(rules?.one || rules?.many) && { from: sources.map(source => describe(source.handle)) },
      ...kind === "clip" && { loop: loop ?? null, seconds: files.get(about.file ?? "")?.seconds ?? null },
    });
  }

  function gather(value: unknown): Voice[] {
    const voice = inside.get(value as object);
    return Array.isArray(value) ? value.flatMap(gather) : voice ? [voice] : [];
  }

  const sameList = (a: readonly unknown[], b: readonly unknown[]) => a.length === b.length && a.every((item, i) => item === b[i]);

  function reach(roots: Iterable<Voice>) {
    const found = new Set<Voice>(), stack = [...roots];
    for (let voice; (voice = stack.pop());) {
      if (found.has(voice)) continue;
      found.add(voice);
      stack.push(...voice.sources);
    }
    return found;
  }

  function group(places: typeof heard) {
    const devices: Record<string, number[]> = {};
    for (const [device, voice] of places) (devices[device] ??= []).push(voice.number);
    return devices;
  }

  function collect(tick: number, time: number, played: readonly Played[], finished: (id: string) => number | undefined) {
    const now = played.flatMap(({ sound, device }) => gather(sound).map((voice): typeof heard[number] => [device ?? "", voice]));
    for (const [voice, tap] of taps) {
      for (const [id, last] of tap.owners) {
        const at = finished(id);
        if (at === undefined || last < at) tap.owners.delete(id);
      }
      if (!tap.owners.size) taps.delete(voice);
    }
    const ears = [...taps.keys()];
    const heardMoved = now.length !== heard.length || now.some(([device, voice], i) => device !== heard[i][0] || voice !== heard[i][1]);
    const moved = heardMoved || !sameList(ears, tapped);
    if (!moved && !playing.size) return null;
    const beat: Beat = { tick, time, afresh };
    afresh = false;
    if (moved || loose) {
      const next = reach([...now.map(([, voice]) => voice), ...ears]), set: NonNullable<Beat["set"]> = [], drop: number[] = [];
      for (const [voice, number] of playing) {
        if (next.has(voice)) continue;
        drop.push(number);
        voice.number = 0;
        turned.delete(voice);
      }
      const fresh = [...next].filter(voice => !voice.number);
      for (const voice of fresh) {
        voice.number = ++serial;
        voices.set(voice.key, voice);
      }
      for (const voice of next) {
        if (!voice.changed && playing.has(voice)) continue;
        const { fixed: { ...about }, sources, numbers } = voice;
        if (rulesOf[about.kind]?.one || rulesOf[about.kind]?.many) about.from = sources.map(source => source.number);
        set.push([voice.number, about, numbers]);
        voice.sent = numbers;
        voice.changed = false;
        turned.delete(voice);
      }
      playing = new Map(Array.from(next, voice => [voice, voice.number]));
      if (set.length) beat.set = set;
      if (drop.length) beat.drop = drop;
      if (heardMoved || drop.length || fresh.length) beat.heard = group(now);
      if (!sameList(ears, tapped) || drop.length || fresh.length) beat.tapped = ears.map(voice => voice.number);
      [heard, tapped, loose] = [now, ears, false];
      for (const [key, voice] of voices) if (!voice.fresh && !voice.number) voices.delete(key);
      for (const voice of voices.values()) voice.fresh = false;
    }
    const turn: NonNullable<Beat["turn"]> = [];
    for (const voice of turned) {
      voice.numbers.forEach((number, i) => { if (number !== voice.sent[i]) turn.push([voice.number, i, number]); });
      voice.sent = voice.numbers;
    }
    turned.clear();
    if (turn.length) beat.turn = turn;
    return beat;
  }

  const voiceOf = (sound: Sound) => inside.get(sound) ?? fail("listen", "expected a sound");

  function tapOf(sound: Sound, tick: number) {
    const voice = voiceOf(sound);
    let tap = taps.get(voice);
    if (!tap) taps.set(voice, tap = { voice, ring: new Float32Array(4 * HELD), at: 0, rate: 0, owners: new Map() });
    tap.owners.set(owner!, tick + 1);
    return tap;
  }

  function listen(sound: Sound, tick: number): Heard {
    const voice = voiceOf(sound);
    note(() => tapOf(sound, tick));
    const tap = taps.get(voice);
    if (!tap) return Object.freeze({ rate: 0, samples: new Float32Array(2 * HELD) });
    return tap.heard ??= Object.freeze({ rate: tap.rate, samples: tap.ring.subarray(tap.at, tap.at + 2 * HELD) });
  }

  function record(sound: Sound, tick: number, key: object, hear: Hear) {
    (tapOf(sound, tick).users ??= new Map()).set(key, hear);
  }

  function receive(rate: number, numbers: readonly number[] | undefined, blocks: readonly Uint8Array[]) {
    if (!numbers?.length) return;
    const byNumber = new Map(taps.values().map(tap => [tap.voice.number, tap]));
    numbers.forEach((number, i) => {
      const tap = byNumber.get(number);
      if (!tap) return;
      const block = blocks[i], news = new Float32Array(block.buffer, block.byteOffset, block.byteLength / 4).slice(-2 * HELD);
      tap.users?.forEach((hear, key, users) => hear(rate, block) || users.delete(key));
      [tap.rate, tap.heard] = [rate, undefined];
      const { ring } = tap;
      for (const sample of news) {
        ring[tap.at] = ring[tap.at + 2 * HELD] = sample;
        tap.at = (tap.at + 1) % (2 * HELD);
      }
    });
  }

  function reset() {
    voices.clear();
    taps.clear();
    taking();
    loose = true;
  }

  return { isSound, fromCard, asks: () => asked.size > 0, enter, spot, place, begin, create, describe, open, learn, flush, wants, move, opening, follows, collect, listen, record, receive, reset, listens: () => taps.size > 0, leave() {
    owner = undefined;
    taking();
  } };
};
