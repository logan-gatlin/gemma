import { fileName } from "../libraries/core/internal.ts";
import type { SoundFile } from "../libraries/core/internal.ts";
import type { Channel } from "./helper.ts";
import type { Fail, Helper, RanAt, Reels, Sharing } from "./types.ts";

interface Reply extends Partial<SoundFile> { readonly error?: string; readonly window?: number; readonly size?: number }
interface Reader {
  readonly channel: Channel; readonly stamp: string; readonly users: Map<string, number>; readonly active: Set<string>; readonly chunks: Map<number, Float32Array>;
  facts?: SoundFile; reported?: SoundFile | string; error?: string; pending?: number | "open" | "shape"; next?: number; until: number;
}
interface Surroundings extends Reels {
  readonly program: string; readonly channel: Helper["channel"]; readonly sharing: Sharing;
  stamp(file: string): string; exact(): boolean; ticking(): boolean;
}

export default (api: Surroundings) => {
  "use strict";
  const { resolve, wall, place, channel, program, sharing, stamp } = api, fail: Fail = api.fail;
  const readers = new Map<string, Reader>(), FRAMES = 16384, SIZE = (FRAMES + 128) * 8;
  let serial = 0;
  let waiting: (() => boolean) | undefined;

  function close(file: string, reader: Reader) {
    channel.shut(reader.channel);
    readers.delete(file);
    reader.error = "The sound file has closed";
  }

  function ask(reader: Reader, order: "shape" | number) {
    reader.pending = order;
    reader.until = wall() + 90_000;
    channel.tell(reader.channel, order === "shape" ? { shape: true } : { window: order });
  }

  function poll(reader: Reader) {
    if (reader.pending === undefined || reader.error) return;
    const lines = channel.hear<Reply>(reader.channel);
    if (!lines?.length) {
      if (!lines || wall() > reader.until) reader.error = lines ? "The sound took too long to read" : "The program reading the sound stopped";
      return;
    }
    const { error, warning, rate, frames, seconds, shape, window, size } = lines[0], pending = reader.pending;
    reader.pending = undefined;
    if (error) reader.error = error;
    else if (pending === "open" && rate && frames !== undefined && seconds !== undefined)
      reader.facts = { stamp: ++serial, rate, frames, seconds, shape: [] };
    else if (pending === "shape" && reader.facts) {
      if (shape) reader.facts = { ...reader.facts, shape };
    } else if (typeof pending === "number" && window === pending && size === SIZE) {
      const bytes = sharing.read({ file: reader.channel.ring.file, at: 0, size });
      if (bytes) reader.chunks.set(window, new Float32Array(bytes.buffer, bytes.byteOffset, size / 4));
      else reader.error = "The sound samples are missing";
    } else reader.error = "The sound file reader returned an incomplete answer";
    if (warning && reader.facts && reader.facts.warning !== warning) reader.facts = { ...reader.facts, warning };
  }

  function obtain(reader: Reader, path: string, index?: number) {
    function pending() {
      poll(reader);
      if (reader.error || (index === undefined ? reader.facts : reader.chunks.has(index))) return false;
      if (index !== undefined && reader.pending === undefined) ask(reader, index);
      return true;
    }
    if (pending()) {
      if (api.ticking()) waiting = pending;
      throw { passing: "late", message: "Reading a sound file" };
    }
    if (reader.error) throw new Error(reader.error + ": " + path);
  }

  function open(path: string) {
    const [id] = place() ?? fail("soundFile", "only execute can read a sound file");
    const file = resolve(fileName(path)), version = stamp(file);
    let reader = readers.get(file);
    if (reader && reader.stamp !== version) {
      close(file, reader);
      reader = undefined;
    }
    if (!reader) {
      const port = channel.open(program, ["sound-file"]);
      reader = { channel: port, stamp: version, users: new Map(), active: new Set(), chunks: new Map(), pending: "open", until: wall() + 90_000 };
      readers.set(file, reader);
      channel.tell(port, { open: file });
    }
    reader.users.set(id, wall());
    const held = reader;
    if (api.ticking()) {
      held.active.add(id);
      api.note(() => held.active.delete(id));
    }
    obtain(reader, path);
    const facts = reader.facts!;
    return { ...facts, window(index: number) {
      if (!Number.isSafeInteger(index) || index < 0 || index * FRAMES >= facts.frames) fail("soundFile", "outside the sound file");
      obtain(held, path, index);
      const data = held.chunks.get(index)!;
      held.chunks.delete(index);
      held.chunks.set(index, data);
      held.next = index + 1;
      return data;
    } };
  }

  function news() {
    const touched = new Set<string>();
    for (const reader of readers.values()) {
      poll(reader);
      const result = reader.error ?? reader.facts;
      if (result !== reader.reported) {
        reader.reported = result;
        if (reader.error || reader.facts?.warning || reader.facts?.shape.length) for (const id of reader.users.keys()) touched.add(id);
      }
    }
    return touched;
  }

  function flush(ranAt: RanAt) {
    for (const [file, reader] of readers) {
      for (const [id, last] of reader.users) {
        const at = ranAt(id);
        if (at === undefined || at > last && wall() - last > 3000) {
          reader.users.delete(id);
          reader.active.delete(id);
        }
      }
      if (!reader.users.size) {
        close(file, reader);
        continue;
      }
      poll(reader);
      if (reader.error || !reader.facts || reader.pending !== undefined || reader.active.size) continue;
      while (reader.chunks.size > 8) reader.chunks.delete(reader.chunks.keys().next().value!);
      const { next, facts } = reader;
      if (next !== undefined && next * FRAMES < facts.frames && !reader.chunks.has(next)) ask(reader, next);
      else if (!api.exact() && !facts.shape.length) ask(reader, "shape");
    }
  }

  return {
    open, news, flush,
    loading: () => !!waiting,
    reading() { const pending = waiting!; waiting = undefined; return pending; },
    opening: () => readers.values().reduce((sum, reader) => sum + Number(!reader.error && !reader.facts?.shape.length), 0),
    reset() { waiting = undefined; for (const [file, reader] of readers) close(file, reader); },
  };
};
