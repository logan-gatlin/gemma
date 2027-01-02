import { measure, readings, type Pass } from "../libraries/core/r128.ts";
import type { Sound } from "../libraries/core/index.ts";
import type { SoundFile } from "../libraries/core/internal.ts";
import type { Fail, Helper, RanAt, Reels, Sharing } from "./types.ts";

export interface Answer extends Partial<SoundFile> { readonly error?: string; readonly again?: boolean; readonly samples?: Float32Array }
export interface Port { readonly facts?: Omit<SoundFile, "stamp" | "shape">; window(pick: () => number | undefined, give: (answer: Answer) => void): void; hear?(): Answer | undefined; shape?(): void; shut?(): void }
export type Source = (file: string, name: string) => Port;
interface Window { readonly reader: Reader; readonly index: number; readonly samples: Float32Array }
interface Position { readonly id: string; readonly wants: Set<number>; at: number; named: number; asked?: boolean; trouble?: string; pause: number; due: number }
interface Reader {
  readonly source: Source; readonly port: Port; readonly stamp: string; readonly played: () => number; readonly positions: Map<string, Position>; readonly windows: Map<number, Window>;
  facts?: SoundFile; reported?: SoundFile | string; error?: string;
}
interface Surroundings extends Reels {
  readonly program: string; readonly channel: Helper["channel"]; readonly sharing: Sharing; readonly source?: Source;
  snapshot<T>(value: T, path: string, lasts: boolean): T;
  name(path: string): string; stamp(file: string): string; exact(): boolean; ticking(): boolean;
}

const MOST = 96, SOON = 250, SELDOM = 10_000, LATELY = 3000;
const kept = new Set<Window>();

function trim() {
  if (kept.size <= MOST) return;
  for (const window of kept) {
    const { reader: { positions, windows, played }, index } = window;
    if (positions.values().some(({ named, wants }) => played() - named <= LATELY && wants.has(index))) continue;
    kept.delete(window);
    windows.delete(index);
    if (kept.size <= MOST) return;
  }
}

export function forget(source: Source) {
  for (const window of kept) if (window.reader.source === source) kept.delete(window);
}

export default (api: Surroundings) => {
  "use strict";
  const { resolve, wall, place, channel, program, sharing, stamp, source = helper } = api, fail: Fail = api.fail;
  const readers = new Map<string, Reader>();
  const current = new Map<string, Reader>();
  const played = () => wall() - waited;
  let serial = 0, waited = 0;
  let waiting: (() => boolean) | undefined;

  function helper(file: string): Port {
    const port = channel.open(program, ["sound-file"]), orders: (readonly [make: () => object | undefined, give?: (answer: Answer) => void])[] = [];
    let until = 0;
    function send() {
      for (; orders.length; orders.shift()) {
        const order = orders[0][0]();
        if (!order) continue;
        until = wall() + 90_000;
        return channel.tell(port, order);
      }
    }
    function add(...order: typeof orders[number]) {
      if (orders.push(order) === 1) send();
    }
    add(() => ({ open: file }));
    return {
      window(pick, give) {
        add(() => {
          const index = pick();
          return index === undefined ? undefined : { window: index };
        }, give);
      },
      shape() { if (!orders.length) add(() => ({ shape: true })); },
      shut() { channel.shut(port); },
      hear() {
        if (!orders.length) return;
        const lines = channel.hear<Answer & { readonly size?: number }>(port);
        if (!lines) return { error: "The program reading the sound stopped" };
        if (!lines.length) return wall() > until ? { error: "The sound took too long to read" } : undefined;
        const [{ size, ...answer }] = lines, [, give] = orders.shift()!;
        if (!give) {
          send();
          return answer;
        }
        const bytes = size && sharing.read({ file: port.ring.file, at: 0, size });
        give(bytes ? { ...answer, samples: new Float32Array(bytes.buffer, bytes.byteOffset, size / 4) } : { error: "The sound samples are missing", ...answer });
        send();
      },
    };
  }

  function close(file: string, reader: Reader) {
    reader.port.shut?.();
    readers.delete(file);
    for (const key of reader.positions.keys()) current.delete(key);
    for (const window of reader.windows.values()) kept.delete(window);
    reader.error = "The sound file has closed";
  }

  function learn(reader: Reader, { error, warning, rate, mono, frames, seconds, chunk, guard, shape, samples }: Answer) {
    if (error) reader.error = error;
    else if (rate && frames !== undefined && seconds !== undefined && chunk && guard) reader.facts = { stamp: ++serial, rate, mono, frames, seconds, chunk, guard, shape: [] };
    else if (shape && reader.facts) reader.facts = { ...reader.facts, shape };
    else if (shape === undefined && !samples) reader.error = "The sound file reader returned an incomplete answer";
    if (warning && reader.facts && reader.facts.warning !== warning) reader.facts = { ...reader.facts, warning };
  }

  function poll(reader: Reader) {
    const answer = reader.error ? undefined : reader.port.hear?.();
    if (answer) learn(reader, answer);
  }

  const missing = ({ windows }: Reader, { wants }: Position) => wants.values().find(index => !windows.has(index));

  function ask(reader: Reader, position: Position) {
    let index: number | undefined;
    const pick = () => index = reader.error || played() < position.due ? undefined : missing(reader, position);
    if (position.asked || pick() === undefined) return;
    position.asked = true;
    reader.port.window(() => {
      position.asked = pick() !== undefined;
      return index;
    }, answer => {
      position.asked = false;
      if (reader.error) return;
      const { samples, error, again } = answer, others = [...reader.positions.values()];
      if (error && again) {
        for (const other of others) if (played() >= other.due && (other === position || other.asked && missing(reader, other) === index))
          Object.assign(other, { trouble: error, due: played() + other.pause, pause: Math.min(2 * other.pause, SELDOM) });
        return;
      }
      learn(reader, answer);
      if (!samples || index === undefined) return;
      const window = { reader, index, samples };
      reader.windows.set(index, window);
      kept.add(window);
      for (const other of others) if (other === position || other.wants.has(index)) renew(other);
    });
  }

  const renew = (position: Position) => Object.assign(position, { trouble: undefined, due: 0, pause: SOON });

  function hold(reader: Reader, ready: () => unknown, wish?: () => void): never {
    let from = wall();
    if (api.ticking()) waiting = () => {
      waited += wall() - from;
      from = wall();
      poll(reader);
      if (reader.error || ready()) return false;
      wish?.();
      return true;
    };
    throw { passing: "late", message: "Reading a sound file" };
  }

  type Read = (first: number, count: number) => Float32Array | null;
  const originals = new WeakMap<object, { rate: number; mono: boolean; read: Read }>();

  function open(path: string, probe = false) {
    const spot = place() ?? fail("soundFile", "only execute can read a sound file"), key = JSON.stringify(spot);
    const name = api.name(path), file = resolve(name), version = stamp(file);
    let found = readers.get(file);
    if (found && found.stamp !== version) {
      close(file, found);
      found = undefined;
    }
    if (!found) {
      const port = source(file, name);
      found = { source, port, stamp: version, played, positions: new Map(), windows: new Map(), facts: port.facts && { ...port.facts, stamp: ++serial, shape: [] } };
      readers.set(file, found);
    }
    const reader = found, position: Position = reader.positions.get(key) ?? { id: spot[0], wants: new Set(), at: 0, named: 0, pause: SOON, due: 0 };
    const previous = current.get(key);
    if (previous !== reader) {
      previous?.positions.delete(key);
      current.set(key, reader);
    }
    reader.positions.set(key, position);
    position.at = wall();
    position.wants.clear();
    poll(reader);
    const check = () => { if (reader.error) throw new Error(reader.error + ": " + path); };
    check();
    if (probe && !api.exact() && !reader.facts) return null;
    const facts = reader.facts ?? hold(reader, () => reader.facts);
    function want(index: number) {
      if (!Number.isSafeInteger(index) || index < 0 || index * facts.chunk >= facts.frames) fail("soundFile", "outside the sound file");
      position.wants.add(index);
      position.named = played();
    }
    function window(index: number, checkOnly = false) {
      const ready = () => reader.windows.has(index) || position.trouble;
      function wish() {
        want(index);
        if (!ready()) ask(reader, position);
      }
      wish();
      check();
      if (!ready() && (api.exact() || !probe && !checkOnly)) hold(reader, ready, wish);
      const window = reader.windows.get(index);
      if (!window) return null;
      kept.delete(window);
      kept.add(window);
      return window.samples;
    }
    return {
      ...facts, get trouble() { return position.trouble; }, ahead: want, window,
      original(sound: Sound, read: Read) {
        const block = api.snapshot(sound, "sound", true);
        originals.set(block, { rate: facts.rate, mono: !!facts.mono, read });
        return block;
      },
    };
  }

  function news() {
    const touched = new Set<string>();
    for (const reader of readers.values()) {
      poll(reader);
      const result = reader.error ?? reader.facts;
      if (result !== reader.reported) {
        reader.reported = result;
        if (reader.error || reader.facts?.warning || reader.facts?.shape.length) for (const { id } of reader.positions.values()) touched.add(id);
      }
    }
    return touched;
  }

  function flush(ranAt: RanAt) {
    for (const [file, reader] of readers) {
      for (const [key, position] of reader.positions) {
        const { id, at, named, wants } = position, ran = ranAt(id) ?? Infinity, stale = played() - named > LATELY;
        if (stale) renew(position);
        if (stale || ran > at) wants.clear();
        if (ran === Infinity || ran > at && wall() - at > LATELY) {
          reader.positions.delete(key);
          current.delete(key);
        }
      }
      if (!reader.positions.size) {
        close(file, reader);
        continue;
      }
      poll(reader);
      if (reader.error || !reader.facts) continue;
      for (const position of reader.positions.values()) ask(reader, position);
      if (!reader.facts.shape.length && !api.exact()) reader.port.shape?.();
    }
    trim();
  }

  async function loudness(file: string) {
    const port = helper(file);
    let answer: Answer | undefined;
    async function read() {
      while (!answer) {
        answer = port.hear?.() ?? answer;
        if (!answer) await Bun.sleep(1);
      }
      const result = answer;
      answer = undefined;
      return result;
    }
    try {
      const { rate, frames, chunk, guard } = await read();
      if (!rate || !frames || !chunk || guard === undefined) return null;
      let pass: Pass | undefined;
      for (let first = 0; first < frames; first += chunk) {
        port.window(() => first / chunk, result => { answer = result; });
        const { samples } = await read();
        if (!samples) return null;
        const block = samples.subarray(2 * guard, 2 * (guard + Math.min(chunk, frames - first)));
        pass = measure({ rate, samples: block }, first, pass);
      }
      const { integrated, short, left, right, time } = readings(pass);
      const show = (n: number | null) => n?.toFixed(1) ?? "−∞";
      const whole = frames >= 0.4 * rate ? show(integrated) : "—";
      const peak = time === null ? "" : ` at ${time.toFixed(3)} s`;
      return `${whole} LUFS    3 s max  ${frames >= 3 * rate ? show(short) : "—"} LUFS\nL ${show(left)}   R ${show(right)} dBTP${peak}`;
    } finally {
      port.shut?.();
    }
  }

  return {
    open, news, flush, loudness, original: (sound: object) => originals.get(sound),
    loading: () => !!waiting,
    reading() { const pending = waiting!; waiting = undefined; return pending; },
    opening: () => readers.values().reduce((sum, { port, error, facts }) => sum + Number(!!port.shape && !error && !facts?.shape.length), 0),
    reset() { waiting = undefined; for (const [file, reader] of readers) close(file, reader); },
  };
};
