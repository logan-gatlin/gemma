import type { Size } from "../libraries/core/index.ts";
import type { Line, Reader } from "./helper.ts";
import type { Door, Doors, Reels, Shown, Values, Viewer } from "./types.ts";

interface What extends Size { readonly name: string }
interface Hall { readonly file: number; readonly size: number; readonly every: number }
type Free = readonly [hall: number, at: number];
interface Seen extends Pick<Door, "width" | "height" | "given" | "made" | "flight" | "fault"> { ready: boolean; halls: Map<number, Hall>; free: Free[]; watched: boolean; due: number; wish?: { readonly what: What; readonly since: number } | null }
interface News extends Line, Size { readonly hall?: number; readonly file: string; readonly inode: number; readonly every: number; readonly free?: Free; readonly gone?: number; readonly watched?: boolean }
type Read = Reader<What> & Seen;
interface Surroundings extends Reels {
  readonly viewer: Viewer; readonly sameValue: Values["sameValue"]; readonly doors: Doors;
  seen(id: string): (Shown & { readonly on: unknown; readonly name: string }) | undefined; ids(): readonly string[]; news(): void;
}

export default (api: Surroundings) => {
  "use strict";
  const { makeReaders, viewer, sameValue, wall, seen, ids, news, doors: { houses, leave, show } } = api;
  const { closeSync, fstatSync, openSync } = process.getBuiltinModule("node:fs");
  const CALM = 500;
  const lit = new Set<string>(), said = new Map<string, string>();
  let playing = false;
  const { readers, close, tell, hear, use } = makeReaders<What, Seen, News>({
    ...viewer, awake: () => playing, blank: empty,
    broken: "The program that shows this picture to others keeps crashing",
  });
  houses.push(doors);

  function empty({ halls, flight }: Partial<Seen>): Seen {
    halls?.forEach(hall => leave(hall, flight));
    return { width: 0, height: 0, ready: false, halls: new Map(), free: [], watched: false, due: 0, given: undefined, made: null, fault: null };
  }

  function enter(reader: Read, hall: number, { file: path, inode, width, height, every }: News) {
    let file: number;
    try {
      file = openSync(path, "r+");
      if (fstatSync(file).ino !== inode) return closeSync(file);
    } catch {
      return;
    }
    reader.halls.set(hall, { file, size: 4 * width * height, every });
    Object.assign(reader, { width, height, given: undefined, made: null });
  }

  function obey([reader, line]: readonly [reader: Read, line: News]) {
    const { hall, free, gone, watched, error } = line;
    if (hall !== undefined) enter(reader, hall, line);
    if (free && reader.halls.has(free[0])) reader.free.push(free);
    const over = gone !== undefined && reader.halls.get(gone);
    if (over) {
      leave(over, reader.flight);
      reader.halls.delete(gone);
      reader.free = reader.free.filter(([hall]) => hall !== gone);
    }
    if (watched !== undefined) Object.assign(reader, { watched, given: undefined });
    if (error !== undefined) {
      Object.assign(reader, { ready: !error, error: error || null });
      news();
    }
  }

  function take(id: string, reader: Read) {
    const [spot] = reader.free, now = wall();
    if (!reader.watched || !spot || now < reader.due) return null;
    const [number, at] = spot, hall = reader.halls.get(number);
    if (!hall) return null;
    const { file, size, every } = hall, send = (word: string) => () => {
      if (reader.halls.get(number) !== hall) return false;
      reader.free = reader.free.filter(other => other !== spot);
      reader.due = every + (now - reader.due < every ? reader.due : now);
      reader.crashes = 0;
      tell(reader, { [word]: spot });
      lit.add(id);
      return true;
    };
    return { place: { file, at, size }, done: send("full"), black: send("black") };
  }

  function keep(reader: Read, wanted: What) {
    const { width, height } = reader.watched ? reader.what : wanted, what = { name: wanted.name, width, height };
    if (sameValue(what, reader.what)) reader.wish = null;
    else if (!reader.wish || !sameValue(what, reader.wish.what)) reader.wish = { what, since: wall() };
    else if (wall() - reader.wish.since >= CALM) {
      reader.what = what;
      tell(reader, { open: what });
    }
  }

  function drop(id: string) {
    const reader = readers.get(id);
    if (reader) close(reader);
    readers.delete(id);
  }

  function* doors(): Generator<readonly [door: Door, now?: Shown]> {
    if (!playing) return;
    hear().forEach(obey);
    const wanted = new Set(ids());
    for (const id of readers.keys()) if (!wanted.has(id)) drop(id);
    for (const id of wanted) {
      const now = seen(id), known = readers.get(id), size = now?.image?.texture ?? known?.what;
      if (now && !now.on) drop(id);
      else if (size) {
        const { width, height } = size, what = { name: now?.name ?? known?.what.name ?? "", width, height }, reader = known ?? use(id, id, what);
        if (known) keep(known, what);
        yield [Object.assign(reader, { listens: true, take: () => take(id, reader) }), now];
      }
    }
  }

  function play(value: boolean) {
    if (!value || playing) return;
    playing = true;
    show();
  }

  function sent() {
    const ids = [...lit];
    lit.clear();
    return ids;
  }

  const fault = (id: string) => readers.get(id)?.error ?? readers.get(id)?.fault;

  function line(id: string) {
    const reader = readers.get(id), now = seen(id), trouble = fault(id);
    if (!reader) return now && !now.on && !said.has(id) ? `The webcam ${now.name} is off.` : null;
    const { ready, what } = reader;
    if (trouble) return `The webcam ${what.name} has a problem: ${trouble}`;
    return ready ? `The webcam ${what.name} is on, ${what.width} × ${what.height}.` : null;
  }

  function lines() {
    return ids().map(id => {
      const text = line(id);
      if (!text || text === said.get(id)) return null;
      said.set(id, text);
      return text;
    });
  }

  return { play, sent, lines, fault };
};
