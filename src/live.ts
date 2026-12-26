import type { Live } from "../libraries/core/internal.ts";
import type { Picture } from "../libraries/core/index.ts";
import type { Exposed } from "../libraries/graphics/develop.ts";
import type { Line } from "./helper.ts";
import type { Fail, Reels, Viewer } from "./types.ts";

interface Seen { fresh: boolean; facts?: Exposed; shown?: Live }
interface News extends Line { readonly facts?: Exposed; readonly picture?: boolean }

export default (api: Reels & { readonly viewer: Viewer }) => {
  "use strict";
  const { freezeTree, graphics, place, viewer, makeReaders, useDevice } = api, fail: Fail = api.fail;
  let playing = false;
  const { readers, close, tell, hear, load, use, flush, reset } = makeReaders<string, Seen, News>({
    ...viewer, awake: () => playing, blank: () => ({ fresh: false }),
    broken: "This device makes the program that reads it crash",
  });

  function play(value: boolean) {
    playing = value;
    if (!playing) readers.values().forEach(close);
    return playing && readers.size > 0;
  }

  function news() {
    const touched = new Set<string>();
    for (const [reader, { facts, picture, error }] of hear()) {
      if (facts) reader.facts = freezeTree(facts);
      if (picture) Object.assign(reader, { fresh: true, error: null, crashes: 0 });
      if (error) reader.error = error;
      for (const id of reader.users.keys()) touched.add(id);
    }
    return touched;
  }

  function open(device: unknown): Live | null {
    if (typeof device !== "string" || !device) fail("openLive", "expected the name of a device");
    const [id] = place() ?? fail("openLive", "only execute can open a device, and not in the background");
    useDevice();
    const reader = use(device, id, device);
    if (reader.error) throw reader.error;
    if (reader.fresh && reader.facts) {
      const { develop, sizeOf } = graphics("develop.ts"), [width, height] = sizeOf(reader.facts);
      reader.shown = Object.freeze({ width, height, picture: develop(reader.facts, load(reader)) });
      reader.fresh = false;
      tell(reader, { next: null });
    }
    return reader.shown ?? null;
  }

  function read(address: string, still: boolean): Picture | null {
    const [, scheme, name] = /^(.*?):(.*)$/s.exec(address) ?? [], device = scheme === "camera" ? name : `${scheme === "screen" ? "Screen" : "Window"}#${name}`;
    return (still ? readers.get(device)?.shown : open(device))?.picture ?? null;
  }

  return { open, read, news, flush, reset, play, runs: () => playing && readers.size > 0 };
};
