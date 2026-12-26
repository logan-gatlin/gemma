import type { Picture, Saver, Sound, Table } from "../libraries/core/index.ts";
import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Channel } from "./helper.ts";
import type { FileHandle } from "node:fs/promises";
import type { Clocks, Helper, Media, RanAt, Reels, Sounds, Values } from "./types.ts";

interface Slot { readonly number: number; readonly at: number; readonly size: number; busy?: boolean }
interface Shot { readonly handle: Picture | null; readonly time: number }
interface Flight extends Shot { readonly slot?: Slot; readonly ticket?: ReturnType<Media["copy"]> }
interface Take {
  path: string; setting?: string; moved: boolean; readonly format: Stored; readonly began: number; ended: number | null; flights: Flight[]; readonly slots: Slot[]; end: number; wanted: Shot | null; shown: boolean;
  given?: Picture | null; ear?: Sound | null; channel: Channel | null; finished?: boolean; left?: boolean; trouble?: unknown; stage?: string; lost?: string;
}
interface Film { at: string; goal: string; made?: string; gone?: boolean; readonly setting?: string; trouble?: string | null; learned?: string }
interface Keeper {
  readonly id: string; readonly takes: Set<Take>; readonly films: Set<Film>; seen: Record<string, unknown>; film: Film | null; name: string | null; trouble: string | null; refused: boolean; asked: number; gone: boolean;
  complain(words: string | null): void;
}
interface News { readonly free?: number; readonly stage?: string; readonly saved?: readonly [path: string, trouble: string | null, made: string | null]; readonly error?: string }
interface Surroundings extends Reels {
  readonly program: string; readonly channel: Helper["channel"]; readonly note: Clocks["note"]; readonly trace: Values["trace"]; readonly copy: Media["copy"];
  record(value: Sound, key: object, hear: Parameters<Sounds["record"]>[3]): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { wall, note, place, resolve, program, channel, copy, record, trace } = api;
  const { lstatSync, promises, renameSync, writeFileSync } = process.getBuiltinModule("node:fs");
  const { basename, dirname, extname, join, parse, relative, sep } = process.getBuiltinModule("node:path");
  const MOST = 3, LONG = 1000, GULP = 1 << 20, formats: Table<Stored | undefined> = { ".mp4": "nv12", ".exr": "rgba16f" };
  const savers = new Map<string | Keeper, Keeper & { readonly face: Saver }>(), leaving = new Set<Take>(), taken: (readonly [id: string, setting: string, path: string])[] = [], touched = new Set<string>();
  let performing = false, quiet = false;

  const idle: Saver = Object.freeze({
    playing: false, seconds: null, busy: false, refused: false, name: null, saved: null,
    turned: () => null, start() {}, picture() {}, sound() {}, text() {}, finish() {}, complain() {},
  });

  const passed = (take: Take) => (take.ended ?? wall()) - take.began;
  const lasts = (take?: Take): take is Take => take?.ended === null;

  function tell(take: Take, order: object, ...bytes: readonly Uint8Array[]) {
    if (take.channel) channel.tell(take.channel, order, ...bytes);
  }

  function write(take: Take, words: string, last: string) {
    const bytes = Buffer.from(words + last);
    if (bytes.byteLength) tell(take, { text: [bytes.byteLength, Buffer.byteLength(last)] }, bytes);
  }

  function conclude(take: Take) {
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
    const { width, height } = handle.texture, slot = room(take, (take.format === "rgba16f" ? 8 : 4) * width * height);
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
    let begun = false;
    for (let [flight] = take.flights; flight && (flight.ticket?.done() ?? true); [flight] = take.flights) {
      take.flights.shift();
      land(take, flight);
    }
    if (take.wanted && begin(take, take.wanted)) {
      begun = !!take.wanted.handle;
      take.wanted = null;
    }
    if (take.ended === null || take.finished) return begun;
    const late = wall() - take.ended > (take.shown ? LONG : 10 * LONG);
    if (late) take.wanted = null;
    if (!take.wanted && (!take.flights.length || take.left && late)) {
      conclude(take);
    }
    return begun;
  }

  function finish(take?: Take) {
    if (lasts(take)) take.ended = wall();
  }

  function make(path: string, setting?: string) {
    const take: Take = {
      path, setting, format: formats[extname(path).toLowerCase()] ?? "rgba8", began: wall(), ended: null, moved: false, flights: [], slots: [], end: 0, wanted: null, shown: false,
      channel: channel.open(program, ["save", resolve(".")], { detached: true }),
    };
    tell(take, { open: path });
    return take;
  }

  function outcome(take: Take, lines: readonly News[] | null): News | undefined {
    if (!lines) return lost(take);
    for (const line of lines) {
      if (line.stage) take.stage = line.stage;
      else if (line.free === undefined) return line;
      else take.slots[line.free].busy = false;
    }
  }

  function lost(take: Take): News | undefined {
    const { channel: old, stage } = take, words = "The program that saves files stopped" + (old?.words ? ` (${old.words}).` : ".");
    if (take.lost) return { error: `The recording is still in ${stage}.` };
    if (!stage) return { error: words };
    leaving.add({ ...take });
    finish(take);
    Object.assign(take, { lost: words, finished: true, flights: [], wanted: null, channel: channel.open(program, ["save", resolve(".")], { detached: true }) });
    tell(take, { rescue: stage });
  }

  async function same(...paths: readonly string[]) {
    const files: FileHandle[] = [];
    try {
      for (const path of paths) files.push(await promises.open(path));
      const [{ size }, other] = await Promise.all(files.map(file => file.stat())), pages = files.map(() => Buffer.alloc(GULP));
      if (size !== other.size) return false;
      for (let at = 0; at < size; at += GULP) {
        await Promise.all(files.map((file, i) => file.read(pages[i], 0, GULP, at)));
        if (!pages[0].equals(pages[1])) return false;
      }
      return true;
    } finally {
      for (const file of files) await file.close();
    }
  }

  function mark(path: string) {
    try {
      const { dev, ino } = lstatSync(path, { bigint: true });
      return `${dev} ${ino}`;
    } catch {}
  }

  const lies = (film: Film, path: string) => {
    const found = mark(path);
    return found !== undefined && (film.made ??= found) === found;
  };

  async function bring(film: Film) {
    const { at, goal } = film, { dir, name, ext } = parse(goal), draft = ".gemma-" + crypto.randomUUID();
    if (!lies(film, at)) return lies(film, goal) ? goal : null;
    try {
      for (let copied = false, n = 1;;) {
        const path = n > 1 ? join(dir, `${name} ${n}${ext}`) : goal;
        if (mark(path)) {
          if (await same(at, path).catch(() => false)) {
            film.made = mark(path);
            return path;
          }
          n++;
        } else if (copied) {
          try {
            writeFileSync(path, "", { flag: "wx" });
          } catch (error) {
            if (mark(path)) continue;
            throw error;
          }
          const made = mark(join(dir, draft));
          renameSync(join(dir, draft), path);
          film.made = made;
          return path;
        } else {
          await promises.copyFile(at, join(dir, draft));
          copied = true;
        }
      }
    } finally {
      for (const folder of [dir, dirname(film.goal)]) await promises.rm(join(folder, draft), { force: true }).catch(() => {});
    }
  }

  async function follow(saver: Keeper, film: Film) {
    if (saver.films.has(film)) return;
    saver.films.add(film);
    let trouble = null;
    while (film.at !== film.goal && !trouble) {
      const { at, goal } = film;
      try {
        const brought = await bring(film);
        film.gone = brought === null;
        film.at = brought ?? goal;
        film.goal = join(dirname(film.goal), basename(film.at));
      } catch {
        if (film.goal === goal) trouble = `${basename(at)} could not be copied into this project. It is still in ${dirname(at)}.`;
      }
    }
    saver.films.delete(film);
    if (film.gone && film.trouble === undefined) trouble = `${basename(film.at)} is no longer where it was saved.`;
    settle(saver, film, trouble);
  }

  function settle(saver: Keeper, film: Film, trouble: string | null) {
    const { at, goal, setting } = film, path = relative(resolve("."), at).split(sep).join("/");
    if (trouble || saver.trouble === film.trouble) saver.trouble = trouble;
    film.trouble = trouble;
    if (saver.film === film) saver.name = film.gone ? null : basename(at);
    if (setting && !film.gone && at === goal && film.learned !== path) taken.push([saver.id, setting, film.learned = path]);
    touched.add(saver.id);
  }

  function hear(saver: Keeper, take: Take) {
    const news = outcome(take, take.channel && channel.hear<News>(take.channel));
    if (!news) return;
    if (news.saved) {
      const [at, words, made] = news.saved, trouble = words && [words, take.lost].filter(Boolean).join(" ");
      const film: Film = saver.film = { at, goal: take.moved || trouble ? join(dirname(take.path), basename(at)) : at, made: made ?? mark(at), setting: take.setting };
      if (trouble) saver.trouble = trouble;
      if (trouble && !take.moved) settle(saver, film, at === film.goal ? null : trouble);
      else follow(saver, film);
    } else {
      saver.trouble = take.trouble ? trace(take.trouble) : [news.error, take.lost].filter(Boolean).join(" ");
      touched.add(saver.id);
    }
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

  function news() {
    for (const saver of savers.values()) for (const take of saver.takes) hear(saver, take);
    leave();
    const news = new Set(touched);
    touched.clear();
    return news;
  }

  function now(saver: Keeper) {
    return saver.takes.values().find(lasts);
  }

  const works = ({ takes, films }: Keeper) => takes.size + films.size;

  function complain(this: Keeper, words: string | null) {
    this.trouble = words;
    this.refused = words !== null;
  }

  function face(saver: Keeper): Saver {
    return Object.freeze({
      get playing() { return performing; },
      get seconds() {
        const take = now(saver);
        if (!take) return null;
        note();
        return passed(take) / 1000;
      },
      get busy() { return works(saver) > 0; },
      get refused() { return saver.refused; },
      get name() { return saver.name; },
      get saved() { return saver.film && !saver.film.gone ? saver.film.at : null; },
      turned<T>(name: string, value: T) {
        const old = saver.seen[name];
        saver.seen[name] = value;
        return old === undefined || old === value ? null : value;
      },
      start(path: string, setting?: string) {
        finish(now(saver));
        saver.complain(null);
        try {
          const take = make(resolve(path), setting);
          saver.takes.add(take);
          saver.name = basename(take.path);
        } catch (error) {
          const { alone, message } = error as Error & { readonly alone?: boolean };
          saver.trouble = alone ? "Gemma's program that saves files is missing" : message;
        }
      },
      picture(handle: Picture | null) {
        const take = now(saver);
        if (!take || take.given === handle) return;
        take.given = handle;
        take.wanted = { handle, time: passed(take) };
      },
      sound(value: Sound | null) {
        const take = now(saver);
        if (!take) return;
        take.ear = value;
        if (value) record(value, take, (rate, bytes) => {
          const hears = take.ended === null && take.ear === value;
          if (hears) tell(take, { sound: { size: bytes.byteLength, rate, time: passed(take) / 1000 } }, bytes);
          return hears;
        });
      },
      text(words: string, last = "") {
        const take = now(saver);
        if (!take) return;
        write(take, words, last);
      },
      finish() { finish(now(saver)); },
      complain(words: string | null) { saver.complain(words); },
    });
  }

  function here() {
    const spot = quiet ? undefined : place();
    if (!spot) return idle;
    const key = JSON.stringify(spot);
    let known = savers.get(key);
    if (!known) {
      const saver: Keeper = { id: spot[0], takes: new Set(), films: new Set(), seen: Object.create(null), film: null, name: null, trouble: null, refused: false, asked: 0, gone: false, complain };
      savers.set(key, known = Object.assign(saver, { face: face(saver) }));
    }
    return Object.assign(known, { asked: wall(), gone: false }).face;
  }

  function ran(id: string, start: number) {
    for (const saver of savers.values()) if (saver.id === id && saver.asked < start) saver.gone = true;
  }

  const holds = () => savers.values().flatMap(({ takes }) => [...takes].flatMap(({ wanted, flights }) => [wanted, ...flights].map(shot => shot?.handle ?? null)));

  const each = (visit: (take: Take) => void) => savers.values().forEach(({ takes }) => takes.forEach(visit));

  function play(value: boolean) {
    performing = value;
    if (value) for (const saver of savers.values()) if (saver.refused) saver.complain(null);
    if (!value) each(finish);
    return savers.values().some(works);
  }

  function reset() {
    each(finish);
    for (const saver of savers.values()) saver.seen = Object.create(null);
  }

  function move(place: (path: string) => string) {
    for (const saver of savers.values()) {
      for (const film of new Set(saver.film ? [...saver.films, saver.film] : saver.films)) {
        film.goal = place(film.goal);
        follow(saver, film);
      }
      for (const take of saver.takes) {
        take.path = place(take.path);
        take.moved = true;
        tell(take, { move: take.path });
      }
    }
  }

  function flush(ranAt: RanAt) {
    let begun = false;
    for (const [key, saver] of [...savers]) {
      if (saver.gone ||= ranAt(saver.id) === undefined) {
        saver.takes.forEach(finish);
        savers.delete(key);
        if (works(saver)) savers.set(saver, saver);
      }
      for (const take of saver.takes) begun = tend(take) || begun;
    }
    return begun;
  }

  function end() {
    each(take => {
      finish(take);
      if (!take.finished) conclude(take);
    });
    channel.leave();
  }

  return {
    here, ran, news, play, reset, move, flush, end, holds, taken: (ranAt: RanAt) => taken.splice(0).filter(([id]) => ranAt(id) !== undefined), busy: () => savers.values().reduce((count, saver) => count + works(saver), 0),
    fault: (id: string) => savers.values().find(saver => saver.id === id && saver.trouble)?.trouble, still() { quiet = true; },
  };
};
