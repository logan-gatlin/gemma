export default (api) => {
  "use strict";
  const { fail, freezeTree, resolve, wall, place, texture, program, makeHelper } = api;
  const { closeSync, openSync, readSync, unlinkSync } = process.getBuiltinModule("node:fs");
  const ROW = 8192, NEAR = 0.001, IDLE = 3000, PATIENCE = 90_000;
  const MISSING = "FFmpeg 9 was not found on this computer";
  const ALONE = "Gemma's program for films, gemma-film, is missing";
  const readers = new Map();
  let serial = 0, patient = false;

  const ended = error => () => readers.values().filter(reader => !reader.error).map(({ film }) => ({ film, error })).toArray();
  const { start, tell, hear, pause } = makeHelper({ program, mute: ended(MISSING), over: ended("This film could not be read any further") });

  function open(reader) {
    Object.assign(reader, { film: ++serial, facts: null, error: null, held: new Map() });
    try {
      start();
      tell({ film: reader.film, open: reader.file });
    } catch {
      reader.error = ALONE;
    }
  }

  function close(reader) {
    if (reader.ring !== undefined) closeSync(reader.ring);
    reader.ring = undefined;
    tell({ film: reader.film, close: null });
  }

  function reset() {
    readers.values().forEach(close);
    readers.clear();
  }

  const covers = ([from, to], at) => from <= at && at < to;
  const gap = ([from, to], at) => Math.max(0, from - at, at - to);

  function take(news) {
    const touched = new Set();
    for (const { film, facts, ring, size, slots, error, changed, slot, from, to } of news) {
      const reader = readers.values().find(reader => reader.film === film);
      if (!reader) continue;
      if (changed) {
        close(reader);
        open(reader);
        reader.asks = true;
      } else if (error) {
        reader.error = error;
      } else if (facts) {
        reader.facts = freezeTree(facts);
        Object.assign(reader, { ring: openSync(ring, "r"), size, slots });
        if (patient) reader.shown = undefined;
        if (!reader.shown) reader.face = reader.facts;
        try { unlinkSync(ring); } catch {}
      } else {
        reader.held.set(slot, [from, to]);
        if (reader.shown?.film !== film) Object.assign(reader, { shown: undefined, face: reader.facts });
        reader.asks ||= reader.held.size === reader.slots;
        const { wish, shown } = reader;
        if (!wish || shown && gap([from, to], wish.at) >= gap(shown.span, wish.at)) continue;
      }
      touched.add(reader.id);
    }
    return touched;
  }

  function until(done) {
    for (const end = wall() + PATIENCE; !done();) {
      if (wall() > end) throw "This film took too long to read";
      const news = hear();
      if (news.length) take(news);
      else pause();
    }
  }

  function load(reader, slot) {
    const data = new Uint8Array(reader.size), start = slot * reader.size;
    for (let at = 0; at < data.length;) {
      const count = readSync(reader.ring, data, at, data.length - at, start + at);
      if (!count) throw "The pictures of this film are gone";
      at += count;
    }
    return texture(ROW, data.length / ROW, data);
  }

  function ask(reader) {
    const { held, slots, facts: { seconds }, wish: { at, back } } = reader;
    const far = ([from, to]) => {
      if (covers([from, to], at)) return -1;
      const gap = back ? at - Math.min(to, seconds) : Math.max(from, 0) - at;
      return gap - Math.floor(gap / seconds) * seconds;
    };
    const free = [...held].sort(([, a], [, b]) => far(a) - far(b)).slice(slots * 3 >> 2).map(([slot]) => slot);
    for (const slot of free) held.delete(slot);
    tell({ film: reader.film, want: { at, back, free } });
  }

  function settle(reader, at) {
    const exact = () => reader.held.values().some(span => covers(span, at));
    while (!reader.error && !(reader.facts && exact())) {
      if (reader.facts) ask(reader);
      until(() => reader.error || reader.facts && (exact() || reader.held.size === reader.slots));
    }
  }

  function show(reader, seconds) {
    if (!Number.isFinite(seconds)) fail("film", "expected a time in seconds");
    const at = Math.max(0, seconds) + NEAR, { wish } = reader, step = at - (wish?.at ?? at);
    reader.used = wall();
    reader.wish = { at, back: step ? step < 0 && step > -1 : !!wish?.back };
    if (patient) settle(reader, at);
    else reader.asks ||= !wish || step !== 0;
    if (reader.error) throw reader.error;
    let best = reader.shown, slot;
    for (const [place, span] of reader.held) if (!best || gap(span, at) < gap(best.span, at)) [slot, best] = [place, { span, film: reader.film }];
    if (slot !== undefined) {
      best.picture = load(reader, slot);
      reader.shown = best;
    }
    return reader.shown?.picture ?? null;
  }

  function find(path) {
    if (typeof path !== "string" || !path) fail("openFilm", "expected the path of a film");
    const spot = place() ?? fail("openFilm", "only execute can open a film, and not in the background");
    const file = resolve(path), key = JSON.stringify([spot, file]);
    let reader = readers.get(key);
    if (!reader) {
      readers.set(key, reader = { id: spot[0], file });
      open(reader);
    }
    reader.used = wall();
    if (patient) until(() => reader.facts || reader.error);
    if (reader.error) throw reader.error === MISSING || reader.error === ALONE ? reader.error : `${reader.error}: ${path}`;
    return reader.face && Object.freeze({ ...reader.face, show: seconds => show(reader, seconds) });
  }

  function flush(alive) {
    for (const reader of readers.values()) {
      if (!reader.asks || !reader.facts || reader.error) continue;
      ask(reader);
      reader.asks = false;
    }
    const last = new Map();
    for (const { id, used } of readers.values()) last.set(id, Math.max(used, last.get(id) ?? 0));
    for (const [key, reader] of readers) {
      if (alive(reader.id) && last.get(reader.id) - reader.used < IDLE) continue;
      close(reader);
      readers.delete(key);
    }
  }

  const late = ({ film, facts, error, wish, shown }) => !error && (!facts || !!wish && (shown?.film !== film || !covers(shown.span, wish.at)));
  const waiting = () => readers.values().reduce((count, reader) => count + (late(reader) ? 1 : 0), 0);

  return { open: find, news: () => take(hear()), flush, waiting, reset, patient(value) { patient = value; } };
};
