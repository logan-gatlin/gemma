export default (api) => {
  "use strict";
  const { fail, freezeTree, wall, place, texture, program, makeHelper } = api;
  const { closeSync, openSync, readSync, unlinkSync } = process.getBuiltinModule("node:fs");
  const ROW = 8192, IDLE = 500, AGAIN = 1000;
  const ALONE = "Gemma's program for cameras and screens, gemma-live, is missing";
  const readers = new Map();
  let serial = 0, playing = false, patient = false, until = 0;
  const { start, tell, hear } = makeHelper({
    program,
    mute: () => readers.values().filter(reader => reader.live).map(({ live }) => ({ live, error: "PipeWire was not found on this computer" })).toArray(),
    over() {
      readers.values().forEach(close);
      until = wall() + AGAIN;
      return [];
    },
  });

  function open(reader) {
    reader.live = ++serial;
    reader.error = null;
    try {
      start();
      tell({ live: reader.live, open: reader.device });
    } catch {
      reader.error = ALONE;
    }
  }

  function close(reader) {
    if (reader.live) tell({ live: reader.live, close: null });
    if (reader.ring !== undefined) closeSync(reader.ring);
    Object.assign(reader, { live: 0, ring: undefined, fresh: false });
  }

  function reset() {
    readers.values().forEach(close);
    readers.clear();
  }

  function play(value) {
    playing = value;
    until = 0;
    if (!playing) readers.values().forEach(close);
    return playing && readers.size > 0;
  }

  function news() {
    const touched = new Set();
    for (const { live, ring, size, facts, picture, error } of hear()) {
      const reader = readers.values().find(reader => reader.live === live);
      if (ring) {
        const file = openSync(ring, "r");
        unlinkSync(ring);
        if (!reader) closeSync(file);
        else {
          if (reader.ring !== undefined) closeSync(reader.ring);
          Object.assign(reader, { ring: file, size });
        }
      }
      if (!reader) continue;
      if (facts) reader.facts = facts;
      if (picture) Object.assign(reader, { fresh: true, error: null });
      if (error) reader.error = error;
      for (const id of reader.users.keys()) touched.add(id);
    }
    return touched;
  }

  function load(reader) {
    const data = new Uint8Array(reader.size);
    for (let at = 0; at < data.length;) {
      const count = readSync(reader.ring, data, at, data.length - at, at);
      if (!count) throw "This picture is gone";
      at += count;
    }
    reader.shown = Object.freeze({ ...freezeTree(reader.facts), picture: texture(ROW, data.length / ROW, data) });
    reader.fresh = false;
    tell({ live: reader.live, next: null });
  }

  function find(device) {
    if (typeof device !== "string" || !device) fail("openLive", "expected the name of a device");
    const [id] = place() ?? fail("openLive", "only execute can open a device, and not in the background");
    if (patient) throw "A live picture cannot be exported";
    let reader = readers.get(device);
    if (!reader) readers.set(device, reader = { device, users: new Map(), live: 0, shown: null, error: null });
    reader.users.set(id, wall());
    if (playing && !reader.live && wall() >= until) open(reader);
    if (reader.error) throw reader.error;
    if (reader.fresh) load(reader);
    return reader.shown;
  }

  function flush(alive) {
    const last = new Map();
    for (const { users } of readers.values()) for (const [id, used] of users) last.set(id, Math.max(used, last.get(id) ?? 0));
    for (const [device, reader] of readers) {
      for (const [id, used] of reader.users) if (!alive(id) || last.get(id) - used >= IDLE) reader.users.delete(id);
      if (!reader.users.size) {
        close(reader);
        readers.delete(device);
      } else if (playing && !reader.live && wall() >= until) open(reader);
    }
  }

  return { open: find, news, flush, reset, play, runs: () => playing && readers.size > 0, patient(value) { patient = value; } };
};
