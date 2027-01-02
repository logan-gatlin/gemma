import { fileName, frameRate } from "../libraries/core/internal.ts";
import type { Picture } from "../libraries/core/index.ts";
import type { Film } from "../libraries/core/internal.ts";
import type { Exposed, Plane } from "../libraries/graphics/develop.ts";
import type { Line, Reader } from "./helper.ts";
import type { Fail, RanAt, Reels } from "./types.ts";

type Span = readonly [from: number, to: number, parts: readonly Plane[]];
interface Reel extends Omit<Exposed, "parts"> { readonly seconds: number; readonly unrated?: boolean; readonly rate: number }
interface Wish { readonly at: number; readonly back: boolean; readonly still: boolean }
interface Seen { stamp?: string; facts: Reel | null; held: Map<number, Span>; slots?: number; wish?: Wish; shown?: { readonly span: Span; readonly turn: number; readonly picture: Picture }; face?: Reel | null; asks?: boolean }
interface News extends Line { readonly facts?: Reel; readonly slots?: number; readonly changed?: boolean; readonly slot: number; readonly from: number; readonly to: number; readonly parts: readonly Plane[] }
type Read = Reader<string> & Seen;

export default (api: Reels & { readonly program: string; first(): boolean; stamp(file: string): string }) => {
  "use strict";
  const { freezeTree, graphics, resolve, wall, place, need, program, makeReaders } = api, fail: Fail = api.fail;
  const PATIENCE = 90_000;
  const missing = "FFmpeg 9 was not found on this computer";
  const alone = "Gemma's program for films, gemma-film, is missing";
  let patient = false;
  const { readers, close, tell, hear, load, use, flush, reset, pause, refused } = makeReaders<string, Seen, News>({
    name: "film", program, missing, alone, broken: "This film makes the program that reads it crash", tries: 2,
    blank: () => ({ facts: null, held: new Map() }),
  });

  const covers = ([from, to]: Span, at: number) => from <= at && at < to;
  const gap = (span: Span, at: number) => covers(span, at) ? -1 : Math.max(span[0] - at, at - span[1]);

  function reload(reader: Read) {
    close(reader);
    Object.assign(reader, { crashes: 0, asks: true });
  }

  function news() {
    const touched = new Set<string>();
    for (const [reader, { facts, slots, error, changed, slot, from, to, parts }] of hear()) {
      if (changed) {
        reload(reader);
      } else if (error) {
        reader.error = error;
      } else if (facts) {
        Object.assign(reader, { facts: freezeTree(facts), slots });
        if (patient) reader.shown = undefined;
        if (!reader.shown) reader.face = reader.facts;
      } else {
        const span: Span = [from, to, parts];
        reader.held.set(slot, span);
        if (reader.shown?.turn !== reader.turn && (from < to || !reader.shown)) Object.assign(reader, { shown: undefined, face: reader.facts });
        reader.asks ||= reader.held.size === reader.slots;
        const { wish, shown } = reader;
        if (!wish || shown && gap(span, wish.at) >= gap(shown.span, wish.at)) continue;
      }
      for (const id of reader.users.keys()) touched.add(id);
    }
    return touched;
  }

  function until(done: () => unknown) {
    for (const end = wall() + PATIENCE; !done() && (news(), !done()); pause())
      if (wall() > end) throw "This film took too long to read";
  }

  function ask(reader: Read, { seconds }: Reel, { at, back, still }: Wish) {
    const { held, slots = 0 } = reader;
    const far = (span: Span) => {
      if (covers(span, at)) return -1;
      const [from, to] = span;
      const gap = back ? at - Math.min(to, seconds) : Math.max(from, 0) - at;
      return gap - Math.floor(gap / seconds) * seconds;
    };
    const free = [...held].sort(([, a], [, b]) => far(a) - far(b)).slice(slots * 3 >> 2).map(([slot]) => slot);
    for (const slot of free) held.delete(slot);
    tell(reader, { want: { at, back, still, free } });
  }

  function settle(reader: Read, at: number, wish: Wish) {
    const exact = () => reader.held.values().some(span => covers(span, at));
    while (!reader.error && !(reader.facts && exact())) {
      const { facts, turn } = reader;
      if (facts) ask(reader, facts, wish);
      until(() => reader.error || reader.facts && (!facts || reader.turn !== turn || exact() || reader.held.size === reader.slots));
    }
  }

  let first: (() => boolean) | undefined;
  function hold(reader: Read, ready: () => boolean): never {
    const end = wall() + PATIENCE;
    first = () => {
      news();
      if (wall() > end) reader.error = "This film took too long to read";
      if (reader.error || ready()) return false;
      if (reader.asks && reader.facts && reader.wish) {
        ask(reader, reader.facts, reader.wish);
        reader.asks = false;
      }
      return true;
    };
    throw { passing: "late", message: "Reading the first picture" };
  }

  function aim(reader: Read, at: number) {
    const { wish } = reader, step = at - (wish?.at ?? at);
    reader.asks ||= !patient && (!wish || step !== 0);
    reader.wish = { at, still: !step, back: step ? step < 0 && step > -1 : !!wish?.back };
  }

  const point = (seconds: number) => Math.max(0, seconds) * (1 + Number.EPSILON);

  function show(reader: Read, seconds: number) {
    if (!Number.isFinite(seconds)) fail("film", "expected a time in seconds");
    const at = point(seconds);
    if (api.first()) {
      aim(reader, at);
      const ready = () => reader.held.values().some(span => covers(span, at));
      if (!reader.error && !ready()) hold(reader, ready);
    } else need(() => aim(reader, at));
    if (patient && reader.wish) settle(reader, at, reader.wish);
    if (reader.error) throw reader.error;
    let best = reader.shown?.span, slot: number | undefined;
    const fits = !reader.shown || reader.shown.turn === reader.turn;
    if (fits) for (const [place, span] of reader.held) if (!best || gap(span, at) < gap(best, at)) [slot, best] = [place, span];
    if (best && slot !== undefined && reader.facts)
      reader.shown = { span: best, turn: reader.turn, picture: graphics("develop.ts").develop({ ...reader.facts, parts: best[2] }, load(reader, slot)) };
    return reader.shown?.picture ?? null;
  }

  function open(path: unknown): Film | null {
    if (typeof path !== "string" || !path.trim()) fail("openFilm", "expected the path of a film");
    const spot = place() ?? fail("openFilm", "only execute can open a film, and not in the background");
    const file = resolve(fileName(path)), stamp = api.stamp(file), key = JSON.stringify(spot), old = readers.get(key);
    if (old && old.what !== file) {
      close(old);
      readers.delete(key);
    } else if (old && old.stamp !== stamp) reload(old);
    const reader = use(key, spot[0], file, api.first());
    reader.stamp = stamp;
    if (patient) until(() => reader.facts || reader.error);
    if (reader.error) throw [missing, alone].includes(reader.error) ? reader.error : `${reader.error}: ${path}`;
    if (!reader.face && api.first()) hold(reader, () => !!reader.face);
    if (!reader.face) return null;
    const [width, height] = graphics("develop.ts").sizeOf(reader.face);
    const scale = reader.face.unrated ? frameRate() / reader.face.rate : 1;
    return Object.freeze({
      width, height, seconds: reader.face.seconds / scale,
      show: (seconds: number) => show(reader, seconds * scale),
      ready: (seconds: number) => !!reader.facts && reader.shown?.turn === reader.turn && covers(reader.shown.span, point(seconds * scale)),
    });
  }

  function look(ranAt: RanAt) {
    for (const reader of readers.values()) {
      if (!reader.asks || !reader.facts || !reader.wish || reader.error) continue;
      ask(reader, reader.facts, reader.wish);
      reader.asks = false;
    }
    flush(ranAt);
  }

  const late = ({ turn, facts, error, wish, shown }: Read) => !error && (!facts || !!wish && (shown?.turn !== turn || !covers(shown.span, wish.at)));
  const waiting = () => readers.values().reduce((count, reader) => count + (late(reader) ? 1 : 0), refused());

  return { open, news, flush: look, waiting, used: () => readers.size > 0, loading: () => !!first, reading() {
    const reading = first!;
    first = undefined;
    return reading;
  }, reset() { first = undefined; reset(); }, patient(value: boolean) { patient = value; } };
};
