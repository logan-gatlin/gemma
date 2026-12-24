((memory) => (api) => {
  "use strict";
  const { lists, buffers, images, Undrawn, trace, fail } = api;
  const ROOM = [520, 300], LEAST = 128, SLACK = 64 * 1024 * 1024, TAPS = 3, PATIENCE = 10_000;
  const desks = new Set(), scans = new WeakMap(), carriers = new WeakMap();
  const views = new WeakMap(), blanks = new WeakMap(), rows = new Map();
  let taken = 0, fresh = 0;

  class Seen {
    constructor(view, error, failed) {
      Object.assign(this, { view, error, failed });
    }
  }

  function find(value, visit) {
    if (value === null || typeof value !== "object" || images.has(value) || lists.isPacked(value)) return;
    if (buffers.has(value)) return visit(value);
    const items = Array.isArray(value) ? value : value instanceof Map ? value.values() : Object.values(value);
    for (const item of items) if (item !== null && typeof item === "object") find(item, visit);
  }

  const carries = spec => spec === "any" || !!(spec.texture || spec.mesh || spec.items && carries(spec.items) ||
    spec.union?.some(carries) || spec.tuple?.some(carries) || spec.fields && Object.values(spec.fields).some(carries));

  function carriersOf(plan) {
    if (!carriers.has(plan)) carriers.set(plan, plan.values()
      .filter(({ shapes, outputs }) => carries({ fields: { ...shapes } }) || carries({ fields: outputs }))
      .map(({ id }) => id).toArray());
    return carriers.get(plan);
  }

  function bytesOf(handle) {
    const data = buffers.get(handle);
    if (!(data instanceof Undrawn)) return data.byteLength;
    return (data.samples ? data.size : 0) + (data.remote?.bytes ?? 0);
  }

  function hold(value, draws) {
    if (taken > memory) throw Object.assign(RangeError("There is no memory left for this picture. Use smaller pictures or a shorter delay."), { full: true });
    if (draws) find(value, handle => {
      const data = buffers.get(handle);
      if (data instanceof Undrawn && !data.samples) data.keep();
    });
  }

  function land(value) {
    find(value, handle => {
      const data = buffers.get(handle);
      if (data instanceof Undrawn) data.read();
    });
  }

  function handlesOf(sample) {
    if (!scans.has(sample)) {
      const found = [];
      for (const part of ["raw", "inputs", "value", "pending", "previous"]) find(sample[part] ?? null, handle => found.push(handle));
      scans.set(sample, found);
    }
    return scans.get(sample);
  }

  function living(sims, extra) {
    const alive = new Set();
    function add(handle) {
      if (alive.has(handle)) return;
      alive.add(handle);
      const data = buffers.get(handle);
      if (!(data instanceof Undrawn) || data.samples) return;
      if (data.remote) data.remote.sources.forEach(add);
      else find(data.origin ?? null, add);
    }
    for (const { plan, state } of sims) {
      const ids = carriersOf(plan), { samples, observed, previews, delays } = state;
      for (const known of new Set([samples, observed, previews])) if (known) for (const id of ids) {
        const sample = known.get(id);
        if (sample) handlesOf(sample).forEach(add);
      }
      if (ids.length && delays.size) delays.each(value => find(value, add));
    }
    find(extra, add);
    return alive;
  }

  function tidy(sims, extra) {
    if (fresh < SLACK && taken <= memory && !desks.values().some(desk => desk.restless)) return;
    const alive = living(sims, extra);
    taken = fresh = 0;
    for (const handle of alive) if (handle.texture) taken += bytesOf(handle);
    for (const desk of desks) desk.tend(alive, memory - taken);
  }

  const flush = () => desks.forEach(desk => desk.flush());

  function rest() {
    for (const desk of desks) desk.tend(new Set(), Infinity);
  }

  function samplesOf(format, data) {
    if (data instanceof Float32Array || format.endsWith("8")) return data;
    const { buffer, byteOffset, byteLength } = data;
    return format === "r32f" ? new Float32Array(buffer, byteOffset, byteLength / 4)
      : Float32Array.from(new Float16Array(buffer, byteOffset, byteLength / 2));
  }

  function receive(format, { cells, note, data }) {
    if (Atomics.wait(cells, 0, 0, PATIENCE) === "timed-out") throw Error("The graphics card did not finish this picture.");
    if (Atomics.load(cells, 0) === 1) return samplesOf(format, data);
    throw Error(new TextDecoder().decode(note.slice()).replace(/\0+$/, "").trim() || "The graphics card was reset, so this picture is gone.");
  }

  function shrink({ width, height, format }, data, columns, rows) {
    const size = { width: columns, height: rows };
    if (columns === width && rows === height && format !== "rgba16f") return { ...size, format, data };
    const spots = (count, size, taps) => Int32Array.from({ length: count * taps }, (_, i) => Math.floor((i + 0.5) * size / (count * taps)));
    if (format === "r32f") {
      const across = spots(columns, width, 1), down = spots(rows, height, 1), out = new Float32Array(columns * rows);
      for (let y = 0, i = 0; y < rows; y++) for (let x = 0; x < columns; x++) out[i++] = data[down[y] * width + across[x]];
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
    const out = new Uint8ClampedArray(4 * columns * rows), most = format === "rgba8" ? 255 : 1, scale = 255 / most;
    for (let row = 0, i = 0; row < rows; row++) for (let x = 0; x < across.length; x += tapsX, i += 4) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let y = row * tapsY; y < (row + 1) * tapsY; y++) for (let k = x; k < x + tapsX; k++) {
        const at = 4 * (down[y] * width + across[k]), alpha = data[at + 3];
        r += data[at] * alpha;
        g += data[at + 1] * alpha;
        b += data[at + 2] * alpha;
        a += alpha;
      }
      if (!a) continue;
      out[i] = r / a * scale;
      out[i + 1] = g / a * scale;
      out[i + 2] = b / a * scale;
      out[i + 3] = a / taps * scale;
    }
    return { ...size, format: "rgba8", data: new Uint8Array(out.buffer) };
  }

  function fit({ width, height }, [w, h]) {
    const scale = Math.min(1, w / width, h / height);
    return [width, height].map(n => Math.max(1, Math.round(n * scale)));
  }

  function ask(handle, room, wait) {
    const data = buffers.get(handle), size = fit(handle.texture, room);
    if (!(data instanceof Undrawn)) return { view: shrink(handle.texture, data, ...size) };
    if (!data.samples && data.remote) {
      const ticket = data.glance(...size, wait);
      if (ticket !== false) return ticket && { ticket };
    }
    return { view: shrink(handle.texture, data.read(), ...size) };
  }

  function look(handle, room = ROOM, wait = false) {
    if (!views.has(handle)) views.set(handle, new Map());
    const known = views.get(handle), key = room.join();
    let item = known.get(key);
    if (item?.view) return item.view;
    try {
      item ??= ask(handle, room, wait);
      if (item) known.set(key, item);
      if (item?.ticket) {
        const view = item.ticket.take(wait);
        if (view === null) known.delete(key);
        item = view && { view };
      }
    } catch (error) {
      item = { view: { error: trace(error) } };
    }
    if (!item) return wait && !known.has(key) ? look(handle, room, wait) : undefined;
    known.set(key, item);
    item.view.handle = handle;
    return item.view;
  }

  const under = ({ handle, room }) => views.get(handle)?.has(room.join());

  function collect(place) {
    if (!place.asked) return;
    const view = look(place.asked.handle, place.asked.room);
    if (view || !under(place.asked)) place.asked = undefined;
    if (view) place.shown = view;
  }

  const current = ({ handle, shown }) => shown?.handle === handle;

  function follow(id, wanted, wait) {
    const old = rows.get(id), next = new Map();
    for (const [path, handle, room] of wanted) {
      const place = old?.get(path) ?? {};
      next.set(path, place);
      place.handle = handle;
      collect(place);
      if (current(place) || place.asked && !wait) continue;
      const view = look(handle, room, wait);
      if (view) place.shown = view;
      else if (under({ handle, room })) place.asked = { handle, room };
    }
    rows.set(id, next);
  }

  function blank(handle, note = null) {
    if (!blanks.has(handle)) blanks.set(handle, new Map());
    const known = blanks.get(handle);
    if (!known.has(note)) known.set(note, { handle, note });
    return known.get(note);
  }

  function shownIn(id) {
    const parts = new Map();
    let late = false;
    for (const place of rows.get(id)?.values() ?? []) {
      collect(place);
      late ||= !current(place);
      parts.set(place.handle, place.shown ?? blank(place.handle));
    }
    return { parts, late, list: [...parts.values()] };
  }

  function roomFor(count) {
    const share = Math.ceil(Math.sqrt(count));
    return ROOM.map(n => Math.max(LEAST, Math.floor(n / share)));
  }

  function glance(handle) {
    if (!handle?.texture || !buffers.has(handle)) fail("glance", "expected a picture");
    const data = buffers.get(handle), view = data instanceof Seen ? data.view : look(handle, ROOM, true);
    const error = data instanceof Seen ? data.error : view.error;
    if (error) throw Error(error);
    if (!view) return null;
    const { width, height, format } = view;
    return { width, height, format, data: view.data.slice() };
  }

  function faultOf(handle) {
    const data = buffers.get(handle);
    if (!(data instanceof Seen)) return look(handle, ROOM, true).error ?? null;
    if (data.error && !data.failed) throw Error(data.error);
    return data.error ?? null;
  }

  function portrait(handles, wait, telling) {
    for (const handle of handles) {
      const view = look(handle, [960, 600], wait);
      if (!view) return undefined;
      if (view.data && telling(view.data)) return view;
    }
    return null;
  }

  return {
    Seen, ROOM, samplesOf, receive, find, hold, land, tidy, flush, rest, follow, shownIn, blank, roomFor, glance, faultOf, portrait,
    enlist: desk => desks.add(desk), grow(bytes) { fresh += bytes; }, leave: id => rows.delete(id), rows,
  };
})
