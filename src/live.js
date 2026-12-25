export default (api) => {
  "use strict";
  const { fail, freezeTree, graphics, place, viewer, makeReaders, useDevice } = api;
  let playing = false;
  const { readers, close, tell, hear, load, use, flush, reset } = makeReaders({
    ...viewer, awake: () => playing, blank: () => ({ fresh: false }),
    broken: "This device makes the program that reads it crash",
  });

  function play(value) {
    playing = value;
    if (!playing) readers.values().forEach(close);
    return playing && readers.size > 0;
  }

  function news() {
    const touched = new Set();
    for (const [reader, { facts, picture, error }] of hear()) {
      if (facts) reader.facts = freezeTree(facts);
      if (picture) Object.assign(reader, { fresh: true, error: null, crashes: 0 });
      if (error) reader.error = error;
      for (const id of reader.users.keys()) touched.add(id);
    }
    return touched;
  }

  function open(device) {
    if (typeof device !== "string" || !device) fail("openLive", "expected the name of a device");
    const [id] = place() ?? fail("openLive", "only execute can open a device, and not in the background");
    useDevice();
    const reader = use(device, id, device);
    if (reader.error) throw reader.error;
    if (reader.fresh) {
      const { develop, sizeOf } = graphics("develop.js"), [width, height] = sizeOf(reader.facts);
      reader.shown = Object.freeze({ width, height, picture: develop(reader.facts, load(reader)) });
      reader.fresh = false;
      tell(reader, { next: null });
    }
    return reader.shown ?? null;
  }

  return { open, news, flush, reset, play, runs: () => playing && readers.size > 0 };
};
