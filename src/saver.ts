import { fileKinds, fileAddress, fileName, rises } from "../libraries/core/internal.ts";
import { convert, cut, standard, type Conversion } from "../libraries/core/blocks.ts";
import type { Picture, Sound } from "../libraries/core/index.ts";
import type { Paper, Saver } from "../libraries/core/internal.ts";
import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Channel } from "./helper.ts";
import type { Clocks, Fail, FrameRate, Helper, Media, RanAt, Reels, Shared, Sharing, Values } from "./types.ts";

interface Slot { readonly number: number; readonly at: number; readonly size: number; busy?: boolean }
interface Shot { readonly paper?: Paper; readonly handle: Picture | null; readonly time: number }
interface Flight extends Shot { readonly slot?: Slot; readonly ticket?: ReturnType<Media["copy"]> }
interface Block { readonly first: number; readonly count: number; readonly value: Sound | null }
interface Track {
  rate?: number; readonly opus: boolean; readonly limit: number; readonly saver: Keeper; through: number; until: number; pending?: Block;
  converting?: { readonly state: Conversion; readonly skip: number };
}
interface Take {
  path: string; readonly film: boolean; readonly turn: number; readonly argument?: string; moves: ((path: string) => string)[]; readonly format: Stored; readonly began: number; ended: number | null; flights: Flight[]; readonly slots: Slot[]; end: number; wanted: Shot | null; told: number;
  readonly file: string; at: number; readonly audio?: Track; seal?: (seconds: number) => string;
  writer?: Worker; remark?: string;
  given?: Picture | null; channel: Channel | null; sent?: Channel; finished?: boolean; ready?: boolean; broken?: boolean; trouble?: unknown; stage?: string; lost?: string; copied?: boolean;
}
interface Film { at: string; readonly turn: number; readonly remark?: string }
interface Keeper {
  readonly id: string; readonly takes: Set<Take>; turn: number; film: Film | null; name: string | null; trouble: string | null; asked: number; gone: boolean;
  audioFormat?: string; warning?: string; last: { readonly pressed?: boolean; readonly high?: boolean }; refused?: { readonly input: boolean; readonly file: string; readonly reason: string };
}
interface News { readonly remark?: string; readonly wrote?: boolean; readonly free?: number; readonly stage?: string; readonly ready?: boolean; readonly saved?: readonly [path: string, trouble: string | null, moves: number]; readonly error?: string }
interface Surroundings extends Reels, Pick<Shared, "closing" | "watch"> {
  changed(id: string): void;
  readonly sharing: Sharing;
  readonly program: string; readonly channel: Helper["channel"]; readonly passes: Clocks["note"]; readonly trace: Values["trace"]; readonly copy: Media["copy"]; readonly printFormat: Media["printFormat"];
  original(sound: Sound): { rate: number; mono: boolean; read(first: number, count: number): Float32Array | null } | undefined;
  isSound(value: unknown): value is Sound;
  span(rate: number): { first: number; count: number; live: boolean };
  readonly warned: (readonly [string | undefined, string])[];
}

export default (api: Surroundings) => {
  "use strict";
  const { wall, closing, watch, note, passes, place, resolve, program, channel, copy, isSound, span, trace } = api, fail: Fail = api.fail;
  const { basename, dirname, extname, relative, sep } = process.getBuiltinModule("node:path");
  const MOST = 3, OFTEN = 250;
  const films = new Map(fileKinds.filter(kind => kind.group === "Films").flatMap(kind => kind.names.map(name => [name, kind] as const)));
  const savers = new Map<string | Keeper, Keeper>(), leaving = new Set<Take>(), taken: (readonly [id: string, argument: string, path: string])[] = [], touched = new Set<string>();
  let performing = false, quiet = false, shooting = false, fixed: number | undefined, fps: FrameRate | undefined, selected: string | undefined;

  function touch(id: string) {
    touched.add(id);
    api.changed(id);
  }

  const idle: Saver = Object.freeze({
    selected: false, file: null, playing: false, seconds: null, busy: false, name: null, saved: null, remark: null,
    trigger: () => null, start() {}, whole() {}, picture() {}, sound() {}, text() {}, finish() {},
  });

  const passed = (take: Take) => (take.ended ?? fixed ?? take.at) - take.began;
  const lasts = (take?: Take): take is Take => take?.ended === null;

  function tell(take: Take, order: object, ...bytes: readonly Uint8Array[]) {
    if (take.channel) channel.tell(take.channel, order, ...bytes);
  }

  function sendBytes(take: Take, bytes: Uint8Array, end?: number) {
    const size = bytes.byteLength;
    if (!size || !take.channel) return;
    const pipe = () => tell(take, end === undefined ? { sound: size } : { text: [size, end] }, bytes);
    if (take.stage) return pipe();
    const at = take.end;
    try {
      api.sharing.write({ file: take.channel.ring.file, at, size }, bytes);
    } catch {
      return pipe();
    }
    take.end += size;
    tell(take, { stored: [at, size, end] });
  }

  function write(take: Take, bytes: Buffer, last: string) {
    sendBytes(take, bytes, Buffer.byteLength(last));
  }

  const sample = (ms: number, rate: number) => Math.round(ms * rate / 1000);

  function send(take: Take, samples: Float32Array, skip = 0) {
    const bytes = samples.subarray(skip * 2);
    sendBytes(take, new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength));
  }

  function flushSound(take: Take, track: Track) {
    if (!track.converting) return;
    const { state, skip } = track.converting;
    if (state.delay) {
      const tail = convert({ rate: state.source, samples: new Float32Array(0) }, track.rate ?? standard, state, state.delay);
      send(take, tail.sound.samples, skip);
    }
    track.converting = undefined;
  }

  function silence(take: Take, track: Track, until: number) {
    if (until <= track.through) return;
    flushSound(take, track);
    while (track.through < until) {
      const count = Math.min(until - track.through, track.rate ?? standard);
      sendBytes(take, Buffer.alloc(count * 8));
      track.through += count;
    }
  }

  function append(take: Take, track: Track, { first, count, value }: Block, end: number) {
    const until = Math.min(first + count, end), from = Math.max(first, track.until);
    if (until < from || until === from && count > 0) return;
    if (first > track.until) silence(take, track, first);
    track.until = until;
    if (!value) return silence(take, track, until);
    const { rate, samples } = value, target = track.rate ?? standard;
    if (!take.film && rate !== target && !track.saver.warning) {
      track.saver.warning = `Sound at ${rate} Hz is being saved at ${target} Hz.`;
      if (fixed !== undefined) api.warned.push([track.saver.id, track.saver.warning]);
      else touch(track.saver.id);
    }
    if (track.converting && track.converting.state.source !== rate) flushSound(take, track);
    const input = from === first ? value : { rate, samples: samples.subarray(2 * Math.round((from - first) * rate / target)) };
    const previous = track.converting?.state, length = cut(input, target, previous, until - track.through);
    const { sound, state, dropped } = convert(input, target, previous, length);
    const { saver } = track;
    if (dropped && dropped > Math.ceil((first + count - until) * rate / target) && !saver.warning) {
      saver.warning = "More sound arrived than fits in the recording. The extra samples were dropped.";
      if (fixed !== undefined) api.warned.push([saver.id, saver.warning]);
      else touch(saver.id);
    }
    const skip = track.converting?.skip ?? state?.delay ?? 0;
    send(take, sound.samples, skip);
    track.converting = state && { state, skip: Math.max(0, skip - sound.samples.length / 2) };
    track.through += length;
  }

  function conclude(take: Take) {
    const { audio, ended } = take;
    if (audio && ended !== null) {
      const end = sample(ended, audio.rate ?? standard);
      if (audio.pending) append(take, audio, audio.pending, end);
      silence(take, audio, end);
      flushSound(take, audio);
      audio.pending = undefined;
    }
    if (take.seal && fixed !== undefined) {
      const end = take.seal(passed(take) / 1000);
      write(take, Buffer.from(end), end);
    }
    tell(take, { finish: [passed(take) / 1000, !take.trouble && !take.broken] });
    take.finished = true;
  }

  function room(take: Take, size: number) {
    const { slots } = take;
    let slot = slots.find(slot => !slot.busy && slot.size === size);
    if (!slot) {
      if (take.ended === null && slots.filter(({ busy }) => busy).length >= MOST) return;
      slot = { number: slots.length, at: take.end, size };
      take.end += size;
      slots.push(slot);
    }
    return slot;
  }

  function begin(take: Take, { handle, time, paper }: Shot) {
    if (!handle) {
      take.flights.push({ handle, time });
      return true;
    }
    const format = paper && !take.film ? api.printFormat(handle) : take.format;
    const { width, height } = handle, slot = room(take, (format === "rgba16f" ? 8 : 4) * width * height);
    if (!slot || !take.channel) return false;
    const ticket = copy(handle, format, { file: take.channel.ring.file, at: slot.at, size: slot.size });
    if (!ticket) return false;
    slot.busy = true;
    take.flights.push({ handle, slot, ticket, time, paper });
    return true;
  }

  function land(take: Take, { handle, slot, ticket, time, paper }: Flight) {
    if (!slot || !ticket) return tell(take, { picture: [null, time / 1000] });
    let done;
    try {
      done = ticket.take(false);
    } catch (error) {
      take.trouble = error;
    }
    if (done) {
      const { width, height, format } = done;
      return tell(take, { picture: [{ slot: slot.number, at: slot.at, width, height, format, paper }, time / 1000] });
    }
    slot.busy = false;
    if (done === null) take.wanted ??= { handle, time, paper };
  }

  function tend(take: Take) {
    if (take.finished || take.writer) return false;
    let begun = false;
    for (let [flight] = take.flights; flight && (flight.ticket?.done() ?? true); [flight] = take.flights) {
      take.flights.shift();
      land(take, flight);
    }
    if (take.wanted && begin(take, take.wanted)) {
      begun = !!take.wanted.handle;
      take.wanted = null;
    }
    if (!shooting && lasts(take) && !take.wanted && !take.flights.length && passed(take) - take.told > OFTEN) {
      take.told = passed(take);
      tell(take, { wait: take.told / 1000 });
    }
    if (take.ended === null) return begun;
    if (!take.wanted && !take.flights.length) conclude(take);
    return begun;
  }

  function finish(take?: Take) {
    if (!lasts(take)) return;
    take.ended = fixed ?? take.at;
    closing.start(take, take.path);
  }

  const talk = () => channel.open(program, ["save", resolve(".")], { finish: true });

  function make(file: string, path: string, turn: number, began: number, audio?: Track, argument?: string, codec?: string) {
    const ending = extname(path).slice(1).toLowerCase(), kind = films.get(ending);
    const film = codec === "sequence" || codec === "animated" || !!kind && (!kind.silent || ending === "apng");
    const opaque = kind && !kind.silent && ending !== "mov" && ending !== "webm";
    const format = ending === "exr" || ending === "dpx" ? "rgba16f" : opaque ? "nv12" : "rgba8";
    const take: Take = {
      file, path, turn, argument, at: began, audio, moves: [], film, format, began, ended: null, flights: [], slots: [], end: 0, wanted: null, told: 0, channel: talk(),
    };
    tell(take, { open: [path, !!audio, fps, codec] });
    return take;
  }

  function outcome(take: Take, lines: readonly News[] | null): News | undefined {
    if (!lines) return lost(take);
    for (const line of lines) {
      if (line.wrote) closing.wrote(take);
      else if (line.stage) take.stage = line.stage;
      else if (line.remark) take.remark = line.remark;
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

  function settle(saver: Keeper, { path, turn, argument, copied, remark }: Take, at: string | null, trouble: string | null) {
    if (trouble) saver.trouble = trouble;
    if (at !== null && turn > (saver.film?.turn ?? 0)) {
      saver.film = { at, turn, remark: trouble ? undefined : remark };
      if (remark && !trouble && fixed !== undefined) api.warned.push([saver.id, remark]);
      if (turn === saver.turn) saver.name = basename(at);
      if (argument && !trouble && !copied && dirname(at) === dirname(path)) taken.push([saver.id, argument, fileAddress(relative(resolve("."), at).split(sep).join("/"))]);
    }
    touch(saver.id);
  }

  function hear(saver: Keeper, take: Take, news: News) {
    if (news.ready) {
      finish(take);
      take.finished = take.ready = true;
      closing.done(take);
      return;
    }
    const [saved, said, known] = news.saved ?? [null, news.error, 0];
    const at = saved && take.moves.slice(known).reduce((path, place) => place(path), saved);
    const trouble = [take.trouble && trace(take.trouble), said, take.lost].filter(Boolean).join(" ");
    if (trouble) console.error(take.path + ": " + trouble);
    settle(saver, take, at, trouble || null);
    saver.takes.delete(take);
    finish(take);
    closing.done(take);
    leaving.add(take);
  }

  function leave() {
    for (const take of leaving) if (take.flights.every(({ ticket }) => ticket?.done() ?? true)) {
      take.writer?.terminate();
      take.writer = undefined;
      if (take.channel) channel.shut(take.channel);
      take.channel = null;
      leaving.delete(take);
    }
  }

  function collect() {
    for (const saver of savers.values()) for (const take of saver.takes) {
      try {
        const news = outcome(take, take.channel && channel.hear<News>(take.channel));
        if (news) hear(saver, take, news);
        else if (closing.expired(take)) {
          if (take.channel) channel.stop(take.channel);
          hear(saver, take, { error: "Gemma stopped saving after ten seconds without a write." });
        }
      } catch (error) {
        hear(saver, take, { error: trace(error) });
      }
    }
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
      console.error(given[1] + ": " + saver.trouble);
      touch(saver.id);
    }
  }

  function face(saver: Keeper): Saver {
    let on: boolean | undefined, begun = false, name: string | undefined;
    const recording = now(saver), chosen = selected === saver.id;
    let audioTrack = recording?.audio;
    const at = recording ? performance.now() : 0;
    if (recording) note(() => { recording.at = at; });
    return Object.freeze<Saver>({
      selected: chosen,
      get audioFormat() { return saver.audioFormat; },
      file: recording?.file ?? null,
      get playing() { return performing; },
      get seconds() {
        if (!(on ?? recording)) return null;
        passes();
        return on || !recording ? 0 : (at - recording.began) / 1000;
      },
      get busy() { return begun || saver.takes.size > 0; },
      get name() { return name ?? saver.name; },
      get remark() { return saver.film?.turn === saver.turn ? saver.film.remark ?? null : null; },
      get saved() { return saver.film ? fileAddress(saver.film.at) : null; },
      trigger(pressed, input, file, check) {
        if (chosen) {
          if (recording) return null;
          const reason = saver.trouble ?? check();
          if (reason) throw new Error(reason);
          return "start";
        }
        const { last, refused } = saver, given = { pressed, high: input === true }, key = pressed && !last.pressed;
        const stop = key || last.high && !given.high, filmed = fixed !== undefined && last.high === undefined;
        const cable = performing && given.high && (rises(given, last, "high") || filmed || refused?.input === true);
        const start = !recording && (key || cable);
        const reason = start || refused && !refused.input && refused.file === file ? check() : null;
        note(() => {
          saver.last = given;
          saver.refused = reason && (start || reason === refused?.reason) ? { input: cable, file, reason } : undefined;
          if (saver.refused?.reason !== refused?.reason) api.changed(saver.id);
        });
        if (recording) return stop ? "stop" : null;
        return start && !reason ? "start" : null;
      },
      start(path: string, argument?: string, audio = false, codec?: string) {
        const file = resolve(fileName(path)), began = performance.now();
        [on, begun, name] = [true, true, basename(file)];
        const ending = extname(file).slice(1).toLowerCase(), film = films.has(ending);
        const opus = ending === "opus" || codec === "opus";
        const limit = opus || ["mp3", "wma", "ac3"].includes(ending) ? standard : Infinity;
        const through = sample(began, standard);
        const track: Track | undefined = audio ? { saver, through, until: through, opus, limit, rate: film ? standard : undefined } : undefined;
        audioTrack = track;
        note(() => {
          finish(now(saver));
          api.changed(saver.id);
          saver.trouble = null;
          saver.warning = undefined;
          saver.audioFormat = undefined;
          if (open(saver, path, file, ++saver.turn, began, track, argument, codec)) saver.name = basename(file);
        });
      },
      whole(worker, { writer, value }) {
        note(() => {
          const take = now(saver);
          if (!take?.channel) return;
          const done = (error?: unknown) => {
            take.trouble = error;
            take.writer?.terminate();
            take.writer = undefined;
            touch(saver.id);
          };
          try {
            const connect: (url: URL) => Worker = Reflect.get(globalThis, Symbol.for("gemma.connect"));
            const own = take.writer = connect(worker);
            own.onmessage = ({ data: { size, warning, error } }) => {
              if (own !== take.writer) return;
              if (!error) tell(take, { stored: [0, size, 0] });
              if (warning) saver.warning = warning;
              done(error);
            };
            own.addEventListener("error", event => {
              if (own === take.writer) done(event.message || "The file could not be written.");
            });
            own.postMessage({ writer: writer.href, value, path: take.path, ring: take.channel.ring.file });
          } catch (error) {
            done(error);
          }
        });
      },
      picture(handle: Picture | null, paper?: Paper) {
        note(() => {
          const take = now(saver);
          if (!take || take.given === handle) return;
          take.given = handle;
          if (shooting && chosen) return;
          take.wanted = { handle, time: passed(take), paper };
        });
      },
      sound(value: Sound | null) {
        if (value && !isSound(value)) fail("saver", "expected a sound");
        const track = audioTrack;
        if (!track || !value && track.rate === undefined) return;
        const source = value && api.original(value);
        const hz = source?.rate ?? value?.rate ?? standard;
        const rate = track.rate ?? (track.opus ? standard : Math.min(hz, track.limit));
        const { first, count, live } = span(rate);
        const mono = !!source?.mono;
        const samples = source && source.rate === rate && value?.rate !== rate ? source.read(first, count) : null;
        const block = { first, count, value: samples ? { samples, rate } : value };
        note(() => {
          const take = now(saver);
          if (take?.audio !== track) return;
          if (track.rate === undefined) {
            track.rate = rate;
            track.through = track.until = sample(take.began, rate);
            tell(take, { rate: [rate, mono] });
            saver.audioFormat = `${hz !== rate ? hz + " → " : ""}${rate} Hz · ${mono ? "Mono" : "Stereo"}`;
            touch(saver.id);
          }
          if (track.pending) append(take, track, track.pending, first);
          track.pending = live ? undefined : block;
          if (live) append(take, track, block, first + count);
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
    const key = JSON.stringify(spot), known: Keeper = savers.get(key) ?? { id: spot[0], takes: new Set(), turn: 0, film: null, name: null, trouble: null, last: {}, asked: 0, gone: false };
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
      if (!value && saver.refused.input) { saver.refused = undefined; api.changed(saver.id); }
      else if (value && !saver.refused.input) touch(saver.id);
    }
    performing = value;
    if (!value) each(finish);
    return savers.values().some(({ takes }) => takes.size);
  }

  function reset() {
    each(finish);
    for (const saver of savers.values()) Object.assign(saver, { last: {}, refused: undefined });
  }

  function move(place: (path: string) => string, from: string, to: string, copied: boolean) {
    for (const saver of savers.values()) {
      for (const take of saver.takes) {
        if (copied) take.copied ||= place(take.path) !== take.path;
        else {
          take.path = place(take.path);
          if (closing.has(take)) closing.start(take, take.path);
          take.moves.push(place);
        }
        tell(take, { move: [from, to, copied] });
      }
      if (copied || !saver.film) continue;
      saver.film.at = place(saver.film.at);
      touch(saver.id);
    }
  }

  function tendOne(take: Take) {
    try {
      return tend(take);
    } catch (error) {
      take.trouble = error;
      finish(take);
      take.wanted = null;
      tell(take, { finish: [passed(take) / 1000, false] });
      take.finished = true;
      return false;
    }
  }

  function flush(ranAt: RanAt) {
    let begun = false;
    for (const [key, saver] of [...savers]) {
      if (saver.gone ||= ranAt(saver.id) === undefined) {
        saver.takes.forEach(finish);
        savers.delete(key);
        api.changed(saver.id);
        if (saver.takes.size) savers.set(saver, saver);
      }
      for (const take of saver.takes) begun = tendOne(take) || begun;
    }
    return begun;
  }

  async function drain(flush: () => void, mode?: "prepare" | "shutdown") {
    for (;;) {
      collect();
      let pending = false, begun = false;
      each(take => {
        if (take.ready && mode === "prepare") return;
        pending = true;
        begun = tendOne(take) || begun;
        if (take.ready) publish(take, false);
        if (mode === "shutdown" && take.finished && fixed === undefined && take.channel && take.channel !== take.sent) {
          take.sent = take.channel;
          channel.end(take.channel);
        }
      });
      if (!pending) return;
      if (begun) flush();
      watch.beat();
      await Bun.sleep(1);
    }
  }

  async function end(flush: () => void) {
    play(false);
    try {
      await drain(flush, "shutdown");
    } finally {
      await channel.leave();
    }
  }

  function publish(take: Take, whole: boolean) {
    if (!take.ready) return;
    take.ready = false;
    closing.start(take, take.path);
    tell(take, { publish: whole && !take.trouble && !take.broken });
  }

  return {
    here, ran, news, play, reset, move, flush, drain, end, holds, taken: (ranAt: RanAt) => taken.splice(0).filter(([id]) => ranAt(id) !== undefined), busy: () => savers.values().reduce((count, saver) => count + saver.takes.size, 0),
    select(id: string) { selected = id; },
    expose(id: string, add: (handle: Picture | null) => Picture | null | undefined) {
      for (const saver of savers.values()) if (saver.id === id) {
        const take = now(saver);
        if (!take?.film) continue;
        const handle = add(take.given ?? null);
        if (handle !== undefined) take.wanted = { handle, time: passed(take) };
      }
    },
    saved(id: string) {
      for (const saver of savers.values()) if (saver.id === id && saver.film) return saver.film.at;
      return null;
    },
    fault(id: string) {
      for (const saver of savers.values()) if (saver.id === id && (faultOf(saver) || saver.warning)) return faultOf(saver) ?? saver.warning;
    },
    frame(ms: number, mute: boolean, rate: FrameRate, shutter = false) {
      shooting = shutter;
      fixed = ms;
      fps = rate;
      quiet = mute;
      performing = !mute;
    },
    pending: () => savers.values().some(saver => saver.takes.values().some(take => !take.ready && (!lasts(take) || take.wanted || take.flights.length))),
    interrupt(failed: (id: string) => boolean) {
      for (const saver of savers.values()) if (saver.takes.size && failed(saver.id)) {
        for (const take of saver.takes) {
          take.broken = true;
          finish(take);
        }
      }
    },
    ready: () => savers.values().some(saver => saver.takes.values().some(take => take.ready)),
    publish(whole: boolean) { each(take => publish(take, whole)); },
    faults() {
      const faults: [string, string][] = [];
      for (const saver of savers.values()) {
        const fault = faultOf(saver);
        if (fault) faults.push([saver.id, fault]);
        if (saver.trouble) api.changed(saver.id);
        saver.trouble = null;
      }
      return faults;
    },
    clear() {
      each(take => {
        take.writer?.terminate();
        take.writer = undefined;
        if (take.channel) channel.shut(take.channel);
        closing.done(take);
      });
      selected = undefined;
      fixed = undefined;
      fps = undefined;
      performing = quiet = shooting = false;
      savers.clear();
      touched.clear();
      taken.length = 0;
    },
  };
};
