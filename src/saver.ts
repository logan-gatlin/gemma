import { fileAddress, fileName } from "../libraries/core/internal.ts";
import type { Picture, Sound, Table } from "../libraries/core/index.ts";
import type { Saver } from "../libraries/core/internal.ts";
import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Channel } from "./helper.ts";
import type { Clocks, Fail, Helper, Media, RanAt, Reels, Sounds, Values } from "./types.ts";

interface Slot { readonly number: number; readonly at: number; readonly size: number; busy?: boolean }
interface Shot { readonly handle: Picture | null; readonly time: number }
interface Flight extends Shot { readonly slot?: Slot; readonly ticket?: ReturnType<Media["copy"]> }
interface Take {
  path: string; readonly turn: number; readonly setting?: string; moves: ((path: string) => string)[]; readonly format: Stored; readonly began: number; ended: number | null; flights: Flight[]; readonly slots: Slot[]; end: number; wanted: Shot | null; shown: boolean; told: number;
  seal?: (seconds: number) => string; ear?: { readonly sound: Sound; readonly from: number; until?: number }; rate?: number; through?: number;
  given?: Picture | null; channel: Channel | null; finished?: boolean; left?: boolean; trouble?: unknown; stage?: string; lost?: string; copied?: boolean;
}
interface Film { at: string; readonly turn: number }
interface Keeper {
  readonly id: string; readonly takes: Set<Take>; turn: number; film: Film | null; name: string | null; trouble: string | null; asked: number; gone: boolean;
  pressed?: boolean; high?: boolean; refused?: { readonly input: boolean; readonly file: string; readonly reason: string };
}
interface News { readonly free?: number; readonly stage?: string; readonly saved?: readonly [path: string, trouble: string | null, moves: number]; readonly error?: string }
interface Surroundings extends Reels {
  readonly program: string; readonly channel: Helper["channel"]; readonly isSound: Sounds["isSound"]; readonly passes: Clocks["note"]; readonly trace: Values["trace"]; readonly copy: Media["copy"];
  record(value: Sound, key: object, hear: Parameters<Sounds["record"]>[3]): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { wall, note, passes, place, resolve, program, channel, copy, isSound, record, trace } = api, fail: Fail = api.fail;
  const { basename, dirname, extname, relative, sep } = process.getBuiltinModule("node:path");
  const MOST = 3, LONG = 1000, OFTEN = 250, CLOSING = 250, formats: Table<Stored | undefined> = { ".mp4": "nv12", ".exr": "rgba16f" };
  const savers = new Map<string | Keeper, Keeper>(), leaving = new Set<Take>(), taken: (readonly [id: string, setting: string, path: string])[] = [], touched = new Set<string>();
  let performing = false, quiet = false, fixed: number | undefined;
  const time = () => fixed ?? wall();

  const idle: Saver = Object.freeze({
    playing: false, seconds: null, busy: false, name: null, saved: null,
    trigger: () => null, start() {}, picture() {}, sound() {}, text() {}, finish() {},
  });

  const passed = (take: Take) => (take.ended ?? time()) - take.began;
  const lasts = (take?: Take): take is Take => take?.ended === null;

  function tell(take: Take, order: object, ...bytes: readonly Uint8Array[]) {
    if (take.channel) channel.tell(take.channel, order, ...bytes);
  }

  function write(take: Take, bytes: Buffer, last: string) {
    if (bytes.byteLength) tell(take, { text: [bytes.byteLength, Buffer.byteLength(last)] }, bytes);
  }

  const sample = (ms: number, rate: number) => Math.round(ms * rate / 1000);
  function silence(take: Take, until: number) {
    const { rate, began } = take;
    if (!rate) return;
    const start = sample(began, rate);
    let at = take.through ?? start;
    while (at < until) {
      const count = Math.min(until - at, rate);
      at += count;
      tell(take, { sound: { size: count * 8, rate, time: (at - start) / rate } }, Buffer.alloc(count * 8));
    }
    take.through = at;
  }

  function conclude(take: Take) {
    if (take.rate && take.ended !== null) silence(take, sample(take.ended, take.rate));
    if (take.seal && fixed !== undefined) {
      const end = take.seal(passed(take) / 1000);
      write(take, Buffer.from(end), end);
    }
    tell(take, { finish: passed(take) / 1000 });
    take.finished = true;
  }

  function room(take: Take, size: number) {
    const { slots } = take;
    let slot = slots.find(slot => !slot.busy && slot.size === size);
    if (!slot) {
      if (slots.filter(({ busy }) => busy).length >= MOST) return;
      slot = { number: slots.length, at: take.end, size };
      take.end += size;
      slots.push(slot);
    }
    return slot;
  }

  function begin(take: Take, { handle, time }: Shot) {
    if (!handle) {
      take.flights.push({ handle, time });
      return true;
    }
    const { width, height } = handle, slot = room(take, (take.format === "rgba16f" ? 8 : 4) * width * height);
    if (!slot || !take.channel) return false;
    const ticket = copy(handle, take.format, { file: take.channel.ring.file, at: slot.at, size: slot.size });
    if (!ticket) return false;
    slot.busy = true;
    take.flights.push({ handle, slot, ticket, time });
    return true;
  }

  function land(take: Take, { handle, slot, ticket, time }: Flight) {
    if (!slot || !ticket) return tell(take, { picture: [null, time / 1000] });
    let done;
    try {
      done = ticket.take(false);
    } catch (error) {
      take.trouble = error;
    }
    if (done) {
      const { width, height, format } = done;
      take.shown = true;
      return tell(take, { picture: [{ slot: slot.number, at: slot.at, width, height, format }, time / 1000] });
    }
    slot.busy = false;
    if (done === null) take.wanted ??= { handle, time };
  }

  function tend(take: Take) {
    if (take.finished) return false;
    let begun = false;
    for (let [flight] = take.flights; flight && (flight.ticket?.done() ?? true); [flight] = take.flights) {
      take.flights.shift();
      land(take, flight);
    }
    if (take.wanted && begin(take, take.wanted)) {
      begun = !!take.wanted.handle;
      take.wanted = null;
    }
    if (lasts(take) && !take.wanted && !take.flights.length && passed(take) - take.told > OFTEN) {
      take.told = passed(take);
      tell(take, { wait: take.told / 1000 });
    }
    if (take.ended === null) return begun;
    const late = fixed === undefined && wall() - take.ended > (take.shown ? LONG : 10 * LONG);
    if (late) take.wanted = null;
    if (!take.wanted && (!take.flights.length || take.left && late)) {
      conclude(take);
    }
    return begun;
  }

  function finish(take?: Take) {
    if (lasts(take)) take.ended = time();
  }

  const talk = () => channel.open(program, ["save", resolve(".")], { detached: true });

  function make(path: string, turn: number, setting?: string) {
    const take: Take = {
      path, turn, setting, moves: [], format: formats[extname(path).toLowerCase()] ?? "rgba8", began: time(), ended: null, flights: [], slots: [], end: 0, wanted: null, shown: false, told: 0, channel: talk(),
    };
    tell(take, { open: path });
    return take;
  }

  function outcome(take: Take, lines: readonly News[] | null): News | undefined {
    if (!lines) return lost(take);
    for (const line of lines) {
      if (line.stage) take.stage = line.stage;
      else if (line.free !== undefined) take.slots[line.free].busy = false;
      else return line;
    }
  }

  function lost(take: Take): News | undefined {
    const { channel: old, stage, path } = take, words = "The program that saves files stopped" + (old?.words ? ` (${old.words}).` : ".");
    if (take.lost) return { error: `Gemma could not recover ${path}. The recording note is in ${stage}.` };
    if (!stage) return { error: words };
    leaving.add({ ...take });
    finish(take);
    Object.assign(take, { lost: words, finished: true, flights: [], wanted: null, moves: [], channel: talk() });
    tell(take, { rescue: [stage, path] });
  }

  function settle(saver: Keeper, { path, turn, setting, copied }: Take, at: string | null, trouble: string | null) {
    if (trouble) saver.trouble = trouble;
    if (at !== null && turn > (saver.film?.turn ?? 0)) {
      saver.film = { at, turn };
      if (turn === saver.turn) saver.name = basename(at);
      if (setting && !copied && dirname(at) === dirname(path)) taken.push([saver.id, setting, fileAddress(relative(resolve("."), at).split(sep).join("/"))]);
    }
    touched.add(saver.id);
  }

  function hear(saver: Keeper, take: Take) {
    const news = outcome(take, take.channel && channel.hear<News>(take.channel));
    if (!news) return;
    const [saved, said, known] = news.saved ?? [null, take.trouble ? trace(take.trouble) : news.error, 0];
    const at = saved && take.moves.slice(known).reduce((path, place) => place(path), saved);
    settle(saver, take, at, said ? [said, take.lost].filter(Boolean).join(" ") : null);
    saver.takes.delete(take);
    take.left = true;
    finish(take);
    leaving.add(take);
  }

  function leave() {
    for (const take of leaving) if (take.flights.every(({ ticket }) => ticket?.done() ?? true)) {
      if (take.channel) channel.shut(take.channel);
      take.channel = null;
      leaving.delete(take);
    }
  }

  function collect() {
    for (const saver of savers.values()) for (const take of saver.takes) hear(saver, take);
    leave();
  }

  function news() {
    collect();
    const news = new Set(touched);
    touched.clear();
    return news;
  }

  function now(saver: Keeper) {
    return saver.takes.values().find(lasts);
  }

  const faultOf = (saver: Keeper) => saver.refused?.reason ?? saver.trouble;

  function open(saver: Keeper, ...given: Parameters<typeof make>) {
    try {
      return saver.takes.add(make(...given));
    } catch (error) {
      const { alone, message } = error as Error & { readonly alone?: boolean };
      saver.trouble = alone ? "Gemma's program that saves files is missing" : message;
      touched.add(saver.id);
    }
  }

  function face(saver: Keeper): Saver {
    let on: boolean | undefined, begun = false, name: string | undefined;
    return Object.freeze<Saver>({
      get playing() { return performing; },
      get seconds() {
        const take = now(saver);
        if (!(on ?? take)) return null;
        passes();
        return on || !take ? 0 : passed(take) / 1000;
      },
      get busy() { return begun || saver.takes.size > 0; },
      get name() { return name ?? saver.name; },
      get saved() { return saver.film ? fileAddress(saver.film.at) : null; },
      trigger(pressed, input, file, check) {
        const key = pressed && !saver.pressed, high = input === true, { refused } = saver;
        const recording = now(saver), stop = key || saver.high && !high;
        const cable = performing && high && (!saver.high || refused?.input === true);
        const start = !recording && (key || cable);
        const reason = start || refused && !refused.input && refused.file === file ? check() : null;
        note(() => {
          saver.pressed = pressed;
          saver.high = high;
          saver.refused = reason && (start || reason === refused?.reason) ? { input: cable, file, reason } : undefined;
        });
        if (recording) return stop ? "stop" : null;
        return start && !reason ? "start" : null;
      },
      start(path: string, setting?: string) {
        const file = resolve(fileName(path));
        [on, begun, name] = [true, true, basename(file)];
        note(() => {
          finish(now(saver));
          saver.trouble = null;
          if (open(saver, file, ++saver.turn, setting)) saver.name = basename(file);
        });
      },
      picture(handle: Picture | null) {
        note(() => {
          const take = now(saver);
          if (!take || take.given === handle) return;
          take.given = handle;
          take.wanted = { handle, time: passed(take) };
        });
      },
      sound(value: Sound | null) {
        if (value && !isSound(value)) fail("saver", "expected a sound");
        note(() => {
          const take = now(saver);
          if (!take) return;
          if (take.ear?.sound !== value) {
            if (take.ear) take.ear.until = time();
            take.ear = value ? { sound: value, from: time() } : undefined;
          }
          const { ear } = take;
          if (ear) record(ear.sound, take, (rate, bytes) => {
            const listening = take.ear === ear && take.ended === null;
            if (fixed === undefined) {
              if (!listening) return false;
            } else {
              const first = sample(fixed, rate) - bytes.byteLength / 8;
              const from = Math.max(first, sample(ear.from, rate), take.through ?? 0);
              const until = sample(Math.min(fixed, take.ended ?? Infinity, ear.until ?? Infinity), rate);
              if (until <= from) return listening;
              take.rate = rate;
              silence(take, from);
              take.through = until;
              bytes = bytes.subarray((from - first) * 8, (until - first) * 8);
            }
            if (bytes.byteLength) tell(take, { sound: { size: bytes.byteLength, rate, time: passed(take) / 1000 } }, bytes);
            return listening;
          });
        });
      },
      text(words: string, last = "", seal?: (seconds: number) => string) {
        const bytes = Buffer.from(words + last);
        note(() => {
          const take = now(saver);
          if (!take) return;
          take.seal = seal;
          write(take, bytes, last);
        });
      },
      finish() {
        on = false;
        note(() => finish(now(saver)));
      },
    });
  }

  function here() {
    const spot = quiet ? undefined : place();
    if (!spot) return idle;
    const key = JSON.stringify(spot), known: Keeper = savers.get(key) ?? { id: spot[0], takes: new Set(), turn: 0, film: null, name: null, trouble: null, asked: 0, gone: false };
    note(() => { savers.set(key, Object.assign(known, { asked: wall(), gone: false })); });
    return face(known);
  }

  function ran(id: string, start: number) {
    for (const saver of savers.values()) if (saver.id === id && saver.asked < start) saver.gone = true;
  }

  const holds = () => savers.values().flatMap(({ takes }) => [...takes].flatMap(({ wanted, flights }) => [wanted, ...flights].map(shot => shot?.handle ?? null)));

  const each = (visit: (take: Take) => void) => savers.values().forEach(({ takes }) => takes.forEach(visit));

  function play(value: boolean) {
    if (performing !== value) for (const saver of savers.values()) if (saver.refused) {
      if (!value && saver.refused.input) saver.refused = undefined;
      else if (value && !saver.refused.input) touched.add(saver.id);
    }
    performing = value;
    if (!value) each(finish);
    return savers.values().some(({ takes }) => takes.size);
  }

  function reset() {
    each(finish);
    for (const saver of savers.values()) saver.pressed = saver.high = saver.refused = undefined;
  }

  function move(place: (path: string) => string, from: string, to: string, copied: boolean) {
    for (const saver of savers.values()) {
      for (const take of saver.takes) {
        if (copied) take.copied ||= place(take.path) !== take.path;
        else {
          take.path = place(take.path);
          take.moves.push(place);
        }
        tell(take, { move: [from, to, copied] });
      }
      if (copied || !saver.film) continue;
      saver.film.at = place(saver.film.at);
      touched.add(saver.id);
    }
  }

  function flush(ranAt: RanAt) {
    let begun = false;
    for (const [key, saver] of [...savers]) {
      if (saver.gone ||= ranAt(saver.id) === undefined) {
        saver.takes.forEach(finish);
        savers.delete(key);
        if (saver.takes.size) savers.set(saver, saver);
      }
      for (const take of saver.takes) begun = tend(take) || begun;
    }
    return begun;
  }

  function close() {
    each(take => {
      if (take.finished) return;
      finish(take);
      for (const flight of take.flights) if (flight.ticket?.done() ?? true) land(take, flight);
      conclude(take);
    });
  }

  async function drain(flush: () => void) {
    const until = wall() + CLOSING;
    for (;;) {
      let pending = false, begun = false;
      each(take => {
        begun = tend(take) || begun;
        pending ||= !take.finished || !take.stage;
      });
      if (!pending) break;
      if (begun) flush();
      if (wall() >= until) break;
      await Bun.sleep(1);
      collect();
    }
    close();
  }

  async function end(flush: () => void) {
    play(false);
    await drain(flush);
    channel.leave();
  }

  return {
    here, ran, news, play, reset, move, flush, drain, end, holds, taken: (ranAt: RanAt) => taken.splice(0).filter(([id]) => ranAt(id) !== undefined), busy: () => savers.values().reduce((count, saver) => count + saver.takes.size, 0),
    fault(id: string) {
      for (const saver of savers.values()) if (saver.id === id && faultOf(saver)) return faultOf(saver);
    },
    frame(ms: number, mute: boolean) {
      fixed = ms;
      quiet = mute;
      performing = !mute;
    },
    pending: () => leaving.size > 0 || savers.values().some(saver => saver.takes.values().some(take => !lasts(take) || take.wanted || take.flights.length)),
    faults: () => savers.values().flatMap(saver => faultOf(saver) ? [[saver.id, faultOf(saver)] as [string, string]] : []).toArray(),
    clear() {
      close();
      fixed = undefined;
      performing = quiet = false;
      savers.clear();
      touched.clear();
      taken.length = 0;
    },
  };
};
