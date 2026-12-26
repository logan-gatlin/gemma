export default (api) => {
  "use strict";
  const { wall, note, place, resolve, program, channel, copy, record, trace } = api;
  const { basename, dirname, extname, join, relative, sep } = process.getBuiltinModule("node:path");
  const MOST = 3, LONG = 1000, formats = { ".mp4": "nv12", ".exr": "rgba16f" };
  const savers = new Map(), leaving = new Set(), taken = [], moved = [];
  let performing = false, quiet = false;

  const idle = Object.freeze({
    playing: false, seconds: null, busy: false, refused: false, name: null, saved: null,
    turned: () => null, start() {}, picture() {}, sound() {}, text() {}, finish() {}, complain() {},
  });

  const passed = take => (take.ended ?? wall()) - take.began;
  const lasts = take => take && take.ended === null;

  function tell(take, order, ...bytes) {
    if (take.channel) channel.tell(take.channel, order, ...bytes);
  }

  function write(take, words) {
    const bytes = Buffer.from(words);
    if (bytes.byteLength) tell(take, { text: bytes.byteLength }, bytes);
  }

  function conclude(take) {
    write(take, take.last);
    tell(take, { finish: passed(take) / 1000 });
    take.finished = true;
  }

  function room(take, size) {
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

  function begin(take, { handle, time }) {
    if (!handle) {
      take.flights.push({ time });
      return true;
    }
    const { width, height } = handle.texture, slot = room(take, (take.format === "rgba16f" ? 8 : 4) * width * height);
    if (!slot) return false;
    const ticket = copy(handle, take.format, { file: take.channel.ring.file, at: slot.at, size: slot.size });
    if (!ticket) return false;
    slot.busy = true;
    take.flights.push({ handle, slot, ticket, time });
    return true;
  }

  function land(take, { handle, slot, ticket, time }) {
    if (!ticket) return tell(take, { picture: [null, time / 1000] });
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

  function tend(take) {
    let begun = false;
    while (take.flights.length && (take.flights[0].ticket?.done() ?? true)) land(take, take.flights.shift());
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

  function finish(take) {
    if (lasts(take)) take.ended = wall();
  }

  function make(path, setting) {
    const take = {
      path, setting, format: formats[extname(path).toLowerCase()] ?? "rgba8", last: "", began: wall(), ended: null, moved: false, flights: [], slots: [], end: 0, wanted: null, shown: false, given: undefined,
    };
    take.channel = channel.open(program, ["save", resolve(".")], { detached: true });
    tell(take, { open: path });
    return take;
  }

  function outcome(take, lines) {
    if (!lines) return { error: "The program that saves files stopped" + (take.channel.words && ` (${take.channel.words})`) };
    for (const line of lines) {
      if (line.free === undefined) return line;
      take.slots[line.free].busy = false;
    }
  }

  async function settle(saver, from, to) {
    const { existsSync, promises } = process.getBuiltinModule("node:fs");
    saver.name = basename(to);
    if (from !== to && !existsSync(to) && existsSync(from)) {
      const folder = dirname(to), draft = join(folder, ".gemma-" + crypto.randomUUID());
      try {
        await promises.mkdir(folder, { recursive: true });
        await promises.copyFile(from, draft);
        await promises.rename(draft, to);
      } catch {
        saver.trouble = `${basename(from)} could not be copied into this project. It is still in ${dirname(from)}.`;
        return promises.rm(draft, { force: true }).catch(() => {});
      }
    }
    saver.saved = to;
    moved.push(saver.id);
  }

  function hear(saver, take) {
    const news = outcome(take, channel.hear(take.channel));
    if (!news) return false;
    if (news.saved) {
      const there = take.moved ? join(dirname(take.path), basename(news.saved)) : news.saved;
      settle(saver, news.saved, there);
      if (take.setting) taken.push([saver.id, take.setting, relative(resolve("."), there).split(sep).join("/")]);
    } else saver.trouble = take.trouble ? trace(take.trouble) : news.error;
    saver.takes.delete(take);
    take.left = true;
    finish(take);
    leaving.add(take);
    return true;
  }

  function leave() {
    for (const take of leaving) if (take.flights.every(({ ticket }) => ticket?.done() ?? true)) {
      channel.shut(take.channel);
      take.channel = undefined;
      leaving.delete(take);
    }
  }

  function news() {
    const touched = new Set(moved.splice(0));
    for (const saver of savers.values()) for (const take of saver.takes) if (hear(saver, take)) touched.add(saver.id);
    leave();
    return touched;
  }

  function now(saver) {
    return saver.takes.values().find(lasts);
  }

  function complain(words) {
    this.trouble = words;
    this.refused = words !== null;
  }

  function face(saver) {
    return Object.freeze({
      get playing() { return performing; },
      get seconds() {
        const take = now(saver);
        if (!take) return null;
        note();
        return passed(take) / 1000;
      },
      get busy() { return saver.takes.size > 0; },
      get refused() { return saver.refused; },
      get name() { return saver.name; },
      get saved() { return saver.saved; },
      turned(name, value) {
        const old = saver.seen[name];
        saver.seen[name] = value;
        return old === undefined || old === value ? null : value;
      },
      start(path, setting) {
        finish(now(saver));
        saver.complain(null);
        try {
          const take = make(resolve(path), setting);
          saver.takes.add(take);
          saver.name = basename(take.path);
        } catch (error) {
          saver.trouble = error.alone ? "Gemma's program that saves files is missing" : error.message;
        }
      },
      picture(handle) {
        const take = now(saver);
        if (!take || take.given === handle) return;
        take.given = handle;
        take.wanted = { handle, time: passed(take) };
      },
      sound(value) {
        const take = now(saver);
        if (!take) return;
        take.ear = value;
        if (value) record(value, take, (rate, bytes) => {
          const hears = take.ended === null && take.ear === value;
          if (hears) tell(take, { sound: { size: bytes.byteLength, rate, time: passed(take) / 1000 } }, bytes);
          return hears;
        });
      },
      text(words, last = "") {
        const take = now(saver);
        if (!take) return;
        write(take, words);
        take.last = last;
      },
      finish() { finish(now(saver)); },
      complain(words) { saver.complain(words); },
    });
  }

  function here() {
    const spot = quiet ? undefined : place();
    if (!spot) return idle;
    const key = JSON.stringify(spot);
    if (!savers.has(key)) {
      const saver = { id: spot[0], takes: new Set(), seen: Object.create(null), saved: null, name: null, trouble: null, refused: false, complain };
      savers.set(key, Object.assign(saver, { face: face(saver) }));
    }
    return Object.assign(savers.get(key), { asked: wall(), gone: false }).face;
  }

  function ran(id, start) {
    for (const saver of savers.values()) if (saver.id === id && saver.asked < start) saver.gone = true;
  }

  const holds = () => savers.values().flatMap(({ takes }) => [...takes].flatMap(({ wanted, flights }) => [wanted, ...flights].map(shot => shot?.handle ?? null)));

  const each = visit => savers.values().forEach(({ takes }) => takes.forEach(visit));

  function play(value) {
    performing = value;
    if (value) for (const saver of savers.values()) if (saver.refused) saver.complain(null);
    if (!value) each(finish);
    return savers.values().some(({ takes }) => takes.size > 0);
  }

  function reset() {
    each(finish);
    for (const saver of savers.values()) saver.seen = Object.create(null);
  }

  function move(place, ranAt) {
    for (const saver of savers.values()) {
      if (ranAt(saver.id) === undefined) {
        for (const take of saver.takes) take.setting = undefined;
        continue;
      }
      if (saver.saved) settle(saver, saver.saved, place(saver.saved));
      for (const take of saver.takes) {
        take.path = place(take.path);
        take.moved = true;
        tell(take, { move: take.path });
      }
    }
  }

  function flush(ranAt) {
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

  function end() {
    each(take => {
      finish(take);
      if (!take.finished) conclude(take);
    });
    channel.leave();
  }

  return {
    here, ran, news, play, reset, move, flush, end, holds, taken: () => taken.splice(0), busy: () => savers.values().reduce((count, { takes }) => count + takes.size, 0),
    fault: id => savers.values().find(saver => saver.id === id && saver.trouble)?.trouble, still() { quiet = true; },
  };
};
