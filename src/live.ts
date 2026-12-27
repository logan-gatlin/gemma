import type { Picture } from "../libraries/core/index.ts";
import type { Exposed } from "../libraries/graphics/develop.ts";
import type { Line } from "./helper.ts";
import type { Reels, Viewer } from "./types.ts";

export interface Exposure { readonly facts: Exposed; readonly stored: Picture }
interface Seen { fresh: boolean; address?: string; facts?: Exposed; frame?: Exposure }
interface News extends Line { readonly facts?: Exposed; readonly picture?: boolean }

export default (api: Reels & { readonly viewer: Viewer }) => {
  "use strict";
  const { freezeTree, graphics, viewer, makeReaders, useDevice } = api;
  let playing = false;
  const { readers, close, tell, hear, load, use, flush, reset } = makeReaders<string | { project: string; address: string }, Seen, News>({
    ...viewer, awake: () => playing, blank: () => ({ fresh: false }),
    broken: "This device makes the program that reads it crash",
  });

  function reopen(address: string) {
    const reader = readers.get(address);
    if (reader) {
      close(reader);
      reader.frame = undefined;
    }
  }

  function play(value: boolean) {
    playing = value;
    if (!playing) readers.values().forEach(close);
    return playing && readers.size > 0;
  }

  function news(changed: (address: string) => void) {
    const touched = new Set<string>();
    for (const [reader, { facts, picture, error }] of hear()) {
      if (facts) reader.facts = freezeTree(facts);
      if (picture) Object.assign(reader, { fresh: true, error: null, crashes: 0 });
      if (error) reader.error = error;
      if (reader.address) changed(reader.address);
      for (const id of reader.users.keys()) touched.add(id);
    }
    return touched;
  }

  function frame(address: string, still: boolean, id: string) {
    if (still) return readers.get(address)?.frame ?? null;
    const device = address.startsWith("camera:") ? address.slice("camera:".length) : { project: api.resolve("."), address };
    useDevice();
    const reader = use(address, id, device);
    reader.address = address;
    if (reader.error) throw reader.error;
    if (reader.fresh && reader.facts) {
      reader.frame = { facts: reader.facts, stored: load(reader) };
      reader.fresh = false;
      tell(reader, { next: null });
    }
    return reader.frame ?? null;
  }

  const shown = new WeakMap<Exposure, Picture>();
  function show(frame: Exposure | null) {
    if (!frame) return null;
    let picture = shown.get(frame);
    if (!picture) {
      picture = graphics("develop.ts").develop(frame.facts, frame.stored);
      shown.set(frame, picture);
    }
    return picture;
  }

  return { show, frame, news, flush, reset, play, reopen, runs: () => playing && readers.size > 0 };
};
