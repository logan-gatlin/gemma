export default (api) => {
  "use strict";
  const { makeReaders, viewer, sameValue, wall, seen, ids, news, doors: { houses, leave, show } } = api;
  const { closeSync, fstatSync, openSync } = process.getBuiltinModule("node:fs");
  const CALM = 500;
  const lit = new Set();
  let playing = false;
  const { readers, close, tell, hear, use } = makeReaders({
    ...viewer, awake: () => playing, blank: empty,
    broken: "The program that shows this picture to others keeps crashing",
  });
  houses.push(doors);

  function empty({ halls, flight }) {
    halls?.forEach(hall => leave(hall, flight));
    return { halls: new Map(), free: [], watched: false, due: 0, given: undefined, made: null, fault: null };
  }

  function enter(reader, { hall, file: path, inode, width, height, every }) {
    let file;
    try {
      file = openSync(path, "r+");
      if (fstatSync(file).ino !== inode) return closeSync(file);
    } catch {
      return;
    }
    reader.halls.set(hall, { file, size: 4 * width * height, every });
    Object.assign(reader, { width, height, given: undefined, made: null });
  }

  function obey([reader, line]) {
    const { hall, free, gone, watched, error } = line;
    if (hall !== undefined) enter(reader, line);
    if (free && reader.halls.has(free[0])) reader.free.push(free);
    if (gone !== undefined && reader.halls.has(gone)) {
      leave(reader.halls.get(gone), reader.flight);
      reader.halls.delete(gone);
      reader.free = reader.free.filter(([hall]) => hall !== gone);
    }
    if (watched !== undefined) Object.assign(reader, { watched, given: undefined });
    if (error !== undefined) {
      reader.error = error || null;
      news();
    }
  }

  function take(id, reader) {
    const [spot] = reader.free, now = wall();
    if (!reader.watched || !spot || now < reader.due) return null;
    const [number, at] = spot, hall = reader.halls.get(number), { file, size, every } = hall;
    const send = word => () => {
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

  function open(id, what) {
    const reader = use(id, id, what);
    return Object.assign(reader, { take: () => take(id, reader), listens: true });
  }

  function keep(reader, wanted) {
    const { width, height } = reader.watched ? reader.what : wanted, what = { name: wanted.name, width, height };
    if (sameValue(what, reader.what)) reader.wish = null;
    else if (!sameValue(what, reader.wish?.what)) reader.wish = { what, since: wall() };
    else if (wall() - reader.wish.since >= CALM) {
      reader.what = what;
      tell(reader, { open: what });
    }
  }

  function drop(id) {
    if (readers.has(id)) close(readers.get(id));
    readers.delete(id);
  }

  function* doors() {
    if (!playing) return;
    hear().forEach(obey);
    const wanted = new Set(ids());
    for (const id of readers.keys()) if (!wanted.has(id)) drop(id);
    for (const id of wanted) {
      const now = seen(id), reader = readers.get(id);
      if (now && !now.on) drop(id);
      else if (now?.image || reader) {
        const { width, height } = now?.image?.texture ?? reader.what, name = now?.name ?? reader.what.name;
        if (reader) keep(reader, { name, width, height });
        yield [reader ?? open(id, { name, width, height }), now];
      }
    }
  }

  function play(value) {
    if (!value || playing) return;
    playing = true;
    show();
  }

  function sent() {
    const ids = [...lit];
    lit.clear();
    return ids;
  }

  return { play, sent, fault: id => readers.get(id)?.error ?? readers.get(id)?.fault };
};
