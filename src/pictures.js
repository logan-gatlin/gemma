export default (memory) => (api) => {
  "use strict";
  const { lists, light, buffers, sheet, watch, wall, Undrawn, Retold, trace, fail, goOn, drawn } = api;
  const ROOM = [512, 300], LEAST = 128, TINY = [LEAST, LEAST], SLACK = 64 * 1024 * 1024, TAPS = 3;
  const [DONE, CROWDED, LOST] = [1, -3, -4];
  const troubles = {
    full: "There is no memory left for this picture. Use smaller pictures or a shorter delay.",
    crowded: "The graphics card has too little free memory for this picture.",
    gone: "The graphics card was reset, so this picture is gone.",
    late: "The graphics card is still at work on this picture.",
  };
  const desks = new Set(), places = new Map(), scans = new WeakMap(), carriers = new WeakMap();
  const views = new WeakMap(), cards = new WeakMap(), blanks = new WeakMap(), turned = new WeakMap(), rows = new Map();
  const formats = {
    rgba8: { channels: 4, Type: Uint8Array, most: 255 }, rgba16f: { channels: 4, Type: Float16Array, most: 1 },
    r8: { channels: 1, Type: Uint8Array, most: 255 }, r32f: { channels: 1, Type: Float32Array, most: 1 },
    rg32f: { channels: 2, Type: Float32Array, most: 1 },
  };
  const holdsNumbers = format => formats[format].Type === Float32Array;
  const steps = 65535;
  const part = n => n > 0 ? n < 1 ? n : 1 : 0;
  const patiences = { tick: watch.budget ? 1500 : 90_000, thread: 10_000, still: 90_000, export: 90_000 }, SOON = 100, TRIFLE = 10, LOOK = 500;
  const missing = [], asked = new Map(), wishes = new Map();
  let taken = 0, fresh = 0, round = 0, patience = "tick", shades;

  function shade(n) {
    shades ??= Uint8Array.from({ length: steps + 1 }, (_, n) => 255 * light.display(n / steps) + 0.5);
    return shades[part(n) * steps + 0.5 | 0];
  }

  const trouble = (passing, come) => ({ message: troubles[passing], passing, come });
  const words = bytes => new TextDecoder().decode(bytes.slice()).replace(/\0+$/, "").trim();

  function wait(cells, cell, old) {
    const start = wall(), rested = patience === "tick" && watch.node ? watch.rested - watch.node.rested : 0;
    let waits = false;
    const late = ms => {
      watch.beat();
      if (patience !== "export" || !watch.waits) return Atomics.wait(cells, cell, old, ms) === "timed-out";
      for (let left = ms; left > 0; left -= waits ? 0 : LOOK) {
        if (Atomics.wait(cells, cell, old, Math.min(left, LOOK)) !== "timed-out") return false;
        const now = desks.values().some(desk => desk.waiting);
        if (now !== waits) watch.waits(waits = now);
      }
      return true;
    };
    watch.awaited = () => wall() - start;
    try {
      if (late(SOON)) {
        const starved = watch.starving();
        for (let ms = Math.max(0, patiences[patience] - SOON - rested); late(ms);)
          if ((ms = starved()) < TRIFLE) throw trouble("late", () => Atomics.load(cells, cell) !== old);
      }
    } finally {
      watch.rested += watch.awaited();
      watch.awaited = null;
      if (waits) watch.waits(false);
    }
    return Atomics.load(cells, cell);
  }

  function answer({ cells, note }) {
    const status = wait(cells, 0, 0);
    if (status === DONE) return true;
    if (status === LOST) return false;
    throw status === CROWDED ? trouble("crowded") : { message: words(note) };
  }

  function formatOf(name) {
    if (!Object.hasOwn(formats, name)) fail("texture", "expected rgba8, rgba16f, r8, r32f or rg32f");
    return formats[name];
  }

  class Seen {
    constructor(view, error, failed, unread) {
      Object.assign(this, { view, error, failed, unread });
    }
  }

  const weights = new WeakMap(), solid = new WeakSet(), HEAVY = 64, MARKED = 16;

  function weigh(value, visit) {
    if (typeof value === "string") return value.startsWith("\0") ? NaN : 1 + (value.length >> 4);
    if (value === null || typeof value !== "object") return 1;
    const known = weights.get(value);
    if (known) return known;
    if (lists.isPacked(value) || lists.isTable(value)) {
      if (visit) lists.far(value).forEach(visit);
      return NaN;
    }
    if (buffers.has(value)) {
      visit?.(value);
      return NaN;
    }
    let weight = 1, most = 0;
    for (const item of Array.isArray(value) ? value : value instanceof Map ? value.values() : Object.values(value)) {
      const own = typeof item === "number" ? 1 : weigh(item, visit);
      weight += own;
      if (typeof item === "object" && own > most) most = own;
      if (!visit && weight !== weight) return NaN;
    }
    if (weight >= MARKED && Object.isFrozen(value)) {
      weights.set(value, weight);
      if (most < HEAVY) solid.add(value);
    }
    return weight;
  }

  const know = (value, weight) => weights.set(value, weight);
  const isSolid = value => solid.has(value);
  const isPlain = value => weigh(value) > 0;
  const isLight = value => weigh(value) < HEAVY;
  const isHeavy = value => weigh(value) >= HEAVY && (typeof value === "string" || weights.has(value));

  function carries(spec, listed) {
    const any = specs => !!specs && Object.values(specs).some(spec => carries(spec, listed));
    return spec === "any" || !!(spec.texture || spec.mesh || spec.items && (listed && spec.items.fields || carries(spec.items, listed)) ||
      any(spec.union) || any(spec.tuple) || any(spec.fields));
  }
  const isCarrier = ({ shapes, outputs }, listed = false) => carries({ fields: { ...shapes } }, listed) || carries({ fields: outputs }, listed);

  function carriersOf(plan) {
    if (!carriers.has(plan)) carriers.set(plan, plan.values().filter(step => isCarrier(step, true)).map(({ id }) => id).toArray());
    return carriers.get(plan);
  }

  function bytesOf(handle) {
    const data = buffers.get(handle), sum = parts => parts.reduce((bytes, part) => bytes + part.byteLength, 0);
    const copies = sum(turned.get(handle)?.values().toArray() ?? []);
    if (!(data instanceof Undrawn)) return copies + (handle.mesh ? sum(Object.values(data)) : data.byteLength);
    return copies + (data.samples || handle.mesh && data.layered ? data.size : 0) + (data.remote?.bytes ?? 0);
  }

  const columnsOf = data => Object.values((data instanceof Undrawn ? data.samples : data) ?? {});

  function hold(value, draws) {
    if (taken > memory) throw trouble("full");
    if (draws) weigh(value, handle => {
      if (handle.desk) return handle.keep();
      const data = buffers.get(handle);
      if (data instanceof Undrawn && !data.samples) data.keep();
      if (handle.mesh) columnsOf(data).forEach(column => column.keep?.());
    });
  }

  function land(value) {
    weigh(value, handle => {
      if (handle.desk) return handle.read();
      const data = buffers.get(handle);
      if (data instanceof Undrawn) data.read();
      if (handle.mesh) columnsOf(data).forEach(column => column.read?.());
    });
  }

  function handlesOf(sample) {
    if (!scans.has(sample)) {
      const found = [];
      for (const part of ["raw", "inputs", "value", "previous"]) weigh(sample[part] ?? null, handle => found.push(handle));
      scans.set(sample, found);
    }
    return scans.get(sample);
  }

  function living(sims, extra) {
    const alive = new Set();
    function add(handle) {
      if (alive.has(handle)) return;
      alive.add(handle);
      if (handle.desk) return handle.sources.forEach(add);
      const data = buffers.get(handle), known = data instanceof Undrawn ? data.samples : data;
      if (handle.mesh) columnsOf(data).forEach(add);
      if (!(data instanceof Undrawn) || known) return;
      if (data.remote) data.remote.sources.forEach(add);
      else weigh(data.origin ?? null, add);
    }
    for (const { plan, state } of sims) {
      const ids = carriersOf(plan), { samples, observed, previews, before, delays } = state;
      for (const known of new Set([samples, observed, previews, before])) if (known) for (const id of ids) {
        const sample = known.get(id);
        if (sample) handlesOf(sample).forEach(add);
      }
      if (ids.length && delays.size) delays.each(value => weigh(value, add));
    }
    weigh(extra, add);
    return alive;
  }

  function join() {
    if (!wishes.size || !desks.values().some(desk => desk.leaving)) return;
    const now = [...wishes.values()];
    wishes.clear();
    for (const wish of now) wish();
  }

  function tidy(sims, extra) {
    join();
    if (fresh < SLACK && taken <= memory && !desks.values().some(desk => desk.restless)) return;
    const alive = living(sims, extra);
    taken = fresh = 0;
    for (const handle of alive) taken += buffers.has(handle) ? handle.texture ? bytesOf(handle) : 0 : handle.desk ? handle.bytes : 0;
    for (const desk of desks) desk.tend(alive, memory - taken);
  }

  function flush() {
    round++;
    join();
    desks.forEach(desk => desk.flush());
  }

  function rest() {
    for (const desk of desks) desk.tend(new Set(), Infinity);
  }

  function samplesOf(format, data) {
    const { Type } = formats[format] ?? formats.rgba8;
    return data instanceof Type ? data : new Type(data.buffer, data.byteOffset, data.byteLength / Type.BYTES_PER_ELEMENT);
  }

  const entry = format => format === "rgba8" ? c => light.bytes[c] : formats[format].most === 1 ? c => c : c => c / 255;

  function filled(pairs) {
    const out = new Float32Array(2 * pairs.length);
    for (let i = 0; i < pairs.length; i += 2) out.set([pairs[i], pairs[i + 1], 0, 1], 2 * i);
    return out;
  }

  function swapped(data) {
    const out = data.slice(), words = new Uint32Array(out.buffer);
    for (let i = 0; i < words.length; i++) {
      const word = words[i];
      words[i] = word >>> 24 && word & 0xff00ff00 | (word & 0xff) << 16 | word >>> 16 & 0xff;
    }
    return out;
  }

  function turn(data, from, to) {
    if (from === to) return data;
    if (from === "bgra8") return turn(swapped(data), "rgba8", to);
    const { most, channels: step } = formats[from], { Type, most: full, channels } = formats[to], bytes = Type === Uint8Array;
    const colored = step === 4, count = data.length / step;
    const enter = entry(from), leave = bytes ? shade : n => n, level = bytes ? n => 255 * part(n) + 0.5 : n => n;
    if (step === 2 && channels > 1) return turn(filled(data), "rgba16f", to);
    if (channels === 2) {
      const out = new Type(2 * count);
      for (let i = 0; i < count; i++) for (let k = 0; k < 2; k++) out[2 * i + k] = enter(data[step * i + (colored ? k : 0)]);
      return out;
    }
    if (channels === 1) {
      const out = new Type(count), painted = bytes ? n => shade(n) / 255 : light.display;
      const tone = step === 1 ? at => enter(data[at]) : step === 2 ? at => Math.hypot(data[at], data[at + 1])
        : at => painted(light.brightness(enter(data[at]), enter(data[at + 1]), enter(data[at + 2]))) * data[at + 3] / most;
      for (let i = 0; i < count; i++) out[i] = level(tone(step * i));
      return out;
    }
    const out = new Type(4 * count);
    for (let i = 0, at = 0; i < out.length; i += 4, at += step) {
      if (colored) {
        out[i] = leave(enter(data[at]));
        out[i + 1] = leave(enter(data[at + 1]));
        out[i + 2] = leave(enter(data[at + 2]));
        out[i + 3] = level(data[at + 3] / most);
      } else {
        out[i] = out[i + 1] = out[i + 2] = leave(enter(data[at]));
        out[i + 3] = full;
      }
    }
    return out;
  }

  function read(handle, format) {
    const data = buffers.get(handle), own = handle.texture.format;
    formatOf(format);
    if (format === own) return data instanceof Undrawn ? data.read() : data;
    if (!turned.has(handle)) turned.set(handle, new Map());
    const copies = turned.get(handle);
    if (!copies.has(format)) {
      const drawn = own === "rgba16f" && format === "rgba8" && data instanceof Undrawn && data.turned(format);
      const copy = drawn ? drawn.slice() : turn(data instanceof Undrawn ? data.read() : data, own, format);
      copies.set(format, copy);
      fresh += copy.byteLength;
    }
    return copies.get(format);
  }

  function receive(format, slot) {
    if (!answer(slot)) throw trouble("gone");
    return samplesOf(format, slot.data);
  }

  function shrink({ width, height, format }, data, columns, rows) {
    const size = { width: columns, height: rows };
    if (columns === width && rows === height && format !== "rgba16f") return { ...size, format, data };
    const spots = (count, size, taps) => Int32Array.from({ length: count * taps }, (_, i) => Math.floor((i + 0.5) * size / (count * taps)));
    if (holdsNumbers(format)) {
      const { channels } = formats[format], across = spots(columns, width, 1), down = spots(rows, height, 1);
      const out = new Float32Array(channels * columns * rows);
      for (let y = 0, i = 0; y < rows; y++) for (const x of across)
        for (let k = 0; k < channels; k++) out[i++] = data[channels * (down[y] * width + x) + k];
      return { ...size, format, data: out };
    }
    const tapsX = Math.min(TAPS, Math.ceil(width / columns)), tapsY = Math.min(TAPS, Math.ceil(height / rows)), taps = tapsX * tapsY;
    const across = spots(columns, width, tapsX), down = spots(rows, height, tapsY);
    if (format === "r8") {
      const out = new Uint8Array(columns * rows);
      for (let row = 0, i = 0; row < rows; row++) for (let x = 0; x < across.length; x += tapsX) {
        let sum = 0;
        for (let y = row * tapsY; y < (row + 1) * tapsY; y++) for (let k = x; k < x + tapsX; k++) sum += data[down[y] * width + across[k]];
        out[i++] = sum / taps + 0.5;
      }
      return { ...size, format, data: out };
    }
    const out = new Uint8ClampedArray(4 * columns * rows), { most } = formats[format];
    const enter = entry(format);
    for (let row = 0, i = 0; row < rows; row++) for (let x = 0; x < across.length; x += tapsX, i += 4) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let y = row * tapsY; y < (row + 1) * tapsY; y++) for (let k = x; k < x + tapsX; k++) {
        const at = 4 * (down[y] * width + across[k]), alpha = data[at + 3];
        r += enter(data[at]) * alpha;
        g += enter(data[at + 1]) * alpha;
        b += enter(data[at + 2]) * alpha;
        a += alpha;
      }
      if (!a) continue;
      out[i] = shade(r / a);
      out[i + 1] = shade(g / a);
      out[i + 2] = shade(b / a);
      out[i + 3] = a / taps * 255 / most;
    }
    return { ...size, format: "rgba8", data: new Uint8Array(out.buffer) };
  }

  function fit({ width, height }, [w, h]) {
    const scale = Math.min(1, w / width, h / height);
    return [width, height].map(n => Math.max(1, Math.round(n * scale)));
  }

  function ask(handle, room, wait, carded) {
    const data = buffers.get(handle), size = fit(handle.texture, room);
    if (data instanceof Undrawn && !data.samples && data.remote) {
      const { format } = handle.texture, to = { format: holdsNumbers(format) ? format : "bgra8", place: size => sheet.take(size) };
      const ticket = data.glance(...size, wait, carded ? to : undefined);
      return ticket && { ticket, place: ticket.place };
    }
    const view = shrink(handle.texture, data instanceof Undrawn ? data.read() : data, ...size);
    return { view: carded && view.format === "rgba8" ? { ...view, format: "bgra8", data: swapped(view.data) } : view };
  }

  function look(handle, room = ROOM, wait = false, carded = false) {
    const store = carded ? cards : views;
    if (!store.has(handle)) store.set(handle, new Map());
    const known = store.get(handle), key = room.join();
    let item = known.get(key);
    const failed = item?.view?.error && item.view;
    if (item?.view && (item.round === round || !stale(item.view))) return item.view;
    if (item?.view) item = undefined;
    try {
      item ??= ask(handle, room, wait, carded);
      if (item) known.set(key, item);
      if (item?.place) places.set(item.place, { known, key, item });
      if (item?.ticket) {
        const view = item.ticket.take(wait);
        if (view === null) known.delete(key);
        item = view && { view, place: item.place };
      }
    } catch (error) {
      if (error?.passing === "late") return undefined;
      item = { view: { error: trace(error), passing: !!error?.passing, by: error?.by } };
      if (failed?.error === item.view.error && failed.by === item.view.by) item.view = failed;
    }
    if (!item) return wait && !known.has(key) ? look(handle, room, wait, carded) : undefined;
    known.set(key, item);
    item.round = round;
    item.view.handle = handle;
    item.view.room = key;
    return item.view;
  }

  const stale = ({ error, passing, handle }) => !!error && (passing || !!buffers.get(handle).samples);

  const under = ({ handle, room }) => cards.get(handle)?.has(room.join());

  function collect(place) {
    if (!place.asked) return;
    const view = look(place.asked.handle, place.asked.room, false, true);
    if (view || !under(place.asked)) place.asked = undefined;
    if (view) place.shown = view;
  }

  const current = ({ handle, room, shown }) => shown?.handle === handle && shown.room === room;

  const fits = (id, room) => rows.get(id)?.room === room.join();

  function follow(id, wanted, wait, room, again) {
    const old = rows.get(id), next = new Map();
    next.room = room.join();
    wishes.delete(id);
    for (const [path, handle, room] of wanted) {
      const place = old?.get(path) ?? {};
      next.set(path, place);
      place.handle = handle;
      place.room = room.join();
      collect(place);
      if (current(place) && !stale(place.shown) || place.asked && !wait) continue;
      const view = look(handle, room, wait, true);
      if (view) place.shown = view;
      else if (under({ handle, room })) place.asked = { handle, room };
      else wishes.set(id, again);
    }
    for (const [path, { shown }] of old ?? []) if (shown?.data && !next.has(path)) {
      const handle = { texture: shown.handle.texture };
      next.set(path, { handle, room: shown.room, shown: { ...shown, handle } });
    }
    rows.set(id, next);
  }

  function sweep() {
    const used = new Set();
    for (const row of rows.values()) for (const { shown, asked } of row.values()) {
      used.add(shown?.data);
      if (asked) used.add(cards.get(asked.handle)?.get(asked.room.join())?.place);
    }
    for (const [place, { known, key, item }] of places) {
      if (used.has(place) || !item.ticket.done()) continue;
      if (known.get(key)?.place === place) known.delete(key);
      places.delete(place);
      sheet.give(place);
    }
  }

  function blank(handle, note = null) {
    if (!blanks.has(handle)) blanks.set(handle, new Map());
    const known = blanks.get(handle);
    if (!known.has(note)) known.set(note, { handle, note });
    return known.get(note);
  }

  function shownIn(id) {
    const parts = new Map(), blames = [], places = [...rows.get(id)?.values() ?? []];
    places.forEach(collect);
    for (const { handle, shown } of [...places.filter(current), ...places.filter(({ shown }) => shown), ...places]) {
      if (parts.has(handle)) continue;
      const other = (shown?.by ?? id) !== id;
      if (other) blames.push(shown);
      parts.set(handle, shown && !other ? shown : blank(handle));
    }
    return { parts, blames, list: [...parts.values()] };
  }

  const late = id => !!rows.get(id)?.values().some(place => !current(place) || stale(place.shown));

  function roomFor(count, room) {
    const share = Math.ceil(Math.sqrt(count));
    return room.map(n => Math.max(Math.min(LEAST, n), Math.floor(n / share)));
  }

  const want = (handle, pixels = false) => asked.set(handle, pixels || !!asked.get(handle));

  function viewOf(handle, pixels) {
    if (!handle?.texture || !buffers.has(handle)) fail("glance", "expected a picture");
    const data = buffers.get(handle);
    if (data.unread) {
      want(handle, pixels);
      return null;
    }
    const view = data instanceof Seen ? data.view : look(handle, ROOM, true);
    if (view === undefined) throw trouble("late", () => !!look(handle));
    const error = data instanceof Seen ? data.error : view.error;
    if (error) throw new Retold(error);
    return view;
  }

  function glance(handle, format = "rgba8") {
    const view = viewOf(handle, true);
    if (!view) return null;
    formatOf(format);
    const { width, height, format: own, data: samples } = view;
    if (!samples) {
      missing.push(view.number);
      want(handle, true);
      return null;
    }
    return { width, height, format, data: own === format ? samples.slice() : turn(samples, own, format) };
  }

  function comes(handle) {
    const data = buffers.get(handle);
    return data instanceof Seen && !data.view && !data.error && !data.unread;
  }

  function faultOf(handle) {
    const data = buffers.get(handle);
    if (!(data instanceof Seen)) return look(handle, ROOM, true)?.error ?? null;
    if (data.unread) want(handle);
    if (data.error && !data.failed) throw new Retold(data.error);
    return data.error ?? null;
  }

  let sitting = {};
  function portrait(who, handles, wait, telling) {
    const room = [960, 600];
    if (sitting.who !== who) sitting = { who, at: 0 };
    for (; sitting.at < handles.length; sitting.at++) {
      const handle = sitting.handle ??= handles[sitting.at], view = look(handle, room, wait);
      if (!view) {
        wishes.set(portrait, () => look(handle, room));
        return undefined;
      }
      sitting.handle = undefined;
      if (view.data && telling(view.data)) {
        sitting = {};
        return view;
      }
    }
    sitting = {};
    return null;
  }

  return {
    Seen, ROOM, TINY, fits, card: Object.freeze({ wait, answer, trouble, words, goOn: quietly => patience === "tick" && goOn(quietly), get patient() { return patience === "export" && !!watch.waits; }, get maker() { return watch.node?.id; }, drawn, wall }), patient(kind) { patience = kind; }, renew() { desks.forEach(desk => desk.renew()); }, isCarrier, bytesOf, formatOf, read, swapped, samplesOf, receive, find: weigh, isPlain, isLight, isHeavy, isSolid, know, hold, land, tidy, flush, rest, sweep, follow, shownIn, late, blank, roomFor, viewOf, glance, missing, asked, want, shrink, comes, faultOf, portrait,
    enlist: desk => desks.add(desk), grow(bytes) { fresh += bytes; }, leave(id) {
      rows.delete(id);
      wishes.delete(id);
    }, rows,
  };
};
