export default (api) => {
  "use strict";
  const { fail, freezeTree, graphics, resolve, wall, place, program, makeReaders } = api;
  const NEAR = 0.001, PATIENCE = 90_000;
  const missing = "FFmpeg 9 was not found on this computer";
  const alone = "Gemma's program for films, gemma-film, is missing";
  let patient = false;
  const { readers, close, tell, hear, load, use, flush, reset, pause } = makeReaders({
    name: "film", program, missing, alone, broken: "This film makes the program that reads it crash", tries: 2,
    blank: () => ({ facts: null, held: new Map() }),
  });

  const covers = ([from, to], at) => from <= at && at < to;
  const gap = ([from, to], at) => Math.max(0, from - at, at - to);

  function news() {
    const touched = new Set();
    for (const [reader, { facts, slots, error, changed, slot, from, to }] of hear()) {
      if (changed) {
        close(reader);
        Object.assign(reader, { crashes: 0, asks: true });
      } else if (error) {
        reader.error = error;
      } else if (facts) {
        Object.assign(reader, { facts: freezeTree(facts), slots });
        if (patient) reader.shown = undefined;
        if (!reader.shown) reader.face = reader.facts;
      } else {
        reader.held.set(slot, [from, to]);
        if (reader.shown?.turn !== reader.turn) Object.assign(reader, { shown: undefined, face: reader.facts });
        reader.asks ||= reader.held.size === reader.slots;
        const { wish, shown } = reader;
        if (!wish || shown && gap([from, to], wish.at) >= gap(shown.span, wish.at)) continue;
      }
      for (const id of reader.users.keys()) touched.add(id);
    }
    return touched;
  }

  function until(done) {
    for (const end = wall() + PATIENCE; !done();) {
      if (wall() > end) throw "This film took too long to read";
      if (!news().size) pause();
    }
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
    tell(reader, { want: { at, back, free } });
  }

  function settle(reader, at) {
    const exact = () => reader.held.values().some(span => covers(span, at));
    while (!reader.error && !(reader.facts && exact())) {
      const { facts, turn } = reader;
      if (facts) ask(reader);
      until(() => reader.error || reader.facts && (!facts || reader.turn !== turn || exact() || reader.held.size === reader.slots));
    }
  }

  function show(reader, seconds) {
    if (!Number.isFinite(seconds)) fail("film", "expected a time in seconds");
    const at = Math.max(0, seconds) + NEAR, { wish } = reader, step = at - (wish?.at ?? at);
    reader.wish = { at, back: step ? step < 0 && step > -1 : !!wish?.back };
    if (patient) settle(reader, at);
    else reader.asks ||= !wish || step !== 0;
    if (reader.error) throw reader.error;
    let best = reader.shown, slot;
    for (const [place, span] of reader.held) if (!best || gap(span, at) < gap(best.span, at)) [slot, best] = [place, { span, turn: reader.turn }];
    if (slot !== undefined) {
      best.picture = graphics("develop.js").develop(reader.facts, load(reader, slot));
      reader.shown = best;
    }
    return reader.shown?.picture ?? null;
  }

  function open(path) {
    if (typeof path !== "string" || !path.trim()) fail("openFilm", "expected the path of a film");
    const spot = place() ?? fail("openFilm", "only execute can open a film, and not in the background");
    const file = resolve(path), reader = use(JSON.stringify([spot, file]), spot[0], file);
    if (patient) until(() => reader.facts || reader.error);
    if (reader.error) throw [missing, alone].includes(reader.error) ? reader.error : `${reader.error}: ${path}`;
    if (!reader.face) return null;
    const [width, height] = graphics("develop.js").sizeOf(reader.face);
    return Object.freeze({ width, height, seconds: reader.face.seconds, show: seconds => show(reader, seconds) });
  }

  function look(ranAt) {
    for (const reader of readers.values()) {
      if (!reader.asks || !reader.facts || !reader.wish || reader.error) continue;
      ask(reader);
      reader.asks = false;
    }
    flush(ranAt);
  }

  const late = ({ turn, facts, error, wish, shown }) => !error && (!facts || !!wish && (shown?.turn !== turn || !covers(shown.span, wish.at)));
  const waiting = () => readers.values().reduce((count, reader) => count + (late(reader) ? 1 : 0), 0);

  return { open, news, flush: look, waiting, reset, patient(value) { patient = value; } };
};
