import type sound from "../src/sound.ts";
import type { Track } from "./decoder.ts";

export interface Library { readonly reader: string; readonly worker: string; readonly tracks: Readonly<Record<string, Track | string>> }
interface File { readonly track: Track; window(index: number): Float32Array | Promise<Float32Array> }
interface Cache { readonly file: File; readonly stamp: number; readonly chunks: Map<number, Float32Array | Error | null>; next?: number; readonly active: Set<string> }

export function reader(find: (path: string) => File | undefined): typeof sound {
  return api => {
    const cache = new Map<Track, Cache>(), frames = 16384;
    let waiting: (() => boolean) | undefined;
    function fetch(item: Cache, index: number) {
      const { file, chunks } = item;
      if (chunks.has(index) || index * frames >= file.track.frames) return;
      const next = file.window(index);
      if (next instanceof Float32Array) chunks.set(index, next);
      else {
        chunks.set(index, null);
        next.then(data => chunks.set(index, data), error => chunks.set(index, new Error(String(error))));
      }
    }
    return {
      open(path) {
        const [id] = api.place() ?? api.fail("soundFile", "only execute can read a sound file");
        const name = api.name(path);
        api.stamp(api.resolve(name));
        const file = find(name);
        if (!file) throw new Error("The page does not include this sound: " + path);
        const { track } = file, { rate, frames, seconds, warning } = track;
        let entry = cache.get(track);
        if (!entry) cache.set(track, entry = { file, stamp: cache.size + 1, chunks: new Map(), active: new Set() });
        const item = entry, { stamp, chunks } = item;
        if (api.ticking()) {
          item.active.add(id);
          api.note(() => item.active.delete(id));
        }
        return { stamp, rate, frames, seconds, warning: warning ?? undefined, shape: [], window(index: number) {
          fetch(item, index);
          const data = chunks.get(index);
          if (data === null) {
            if (api.ticking()) waiting = () => chunks.get(index) === null;
            throw { passing: "late", message: "Reading a sound file" };
          }
          if (data === undefined) throw new Error("Outside the sound file");
          if (data instanceof Error) throw data;
          chunks.delete(index);
          chunks.set(index, data);
          item.next = index + 1;
          return data;
        } };
      },
      news: () => new Set<string>(), opening: () => 0, loading: () => !!waiting,
      reading() { const pending = waiting!; waiting = undefined; return pending; },
      reset() { waiting = undefined; cache.clear(); },
      flush() {
        for (const item of cache.values()) {
          if (item.active.size) continue;
          while (item.chunks.size > 8) item.chunks.delete(item.chunks.keys().next().value!);
          if (item.next !== undefined) fetch(item, item.next);
        }
      },
    };
  };
}

export function library({ tracks, worker }: Library, base: string) {
  const pending = new Map<number, { resolve(data: Float32Array): void; reject(error: string): void }>();
  let thread: Worker | undefined, serial = 0, failed = "", broken = false;
  function open() {
    const workerThread = new Worker(new URL(worker, base), { type: "module" });
    workerThread.onerror = ({ message }) => {
      failed = message || "The sound reader stopped";
      for (const request of pending.values()) request.reject(failed);
      pending.clear();
    };
    workerThread.onmessage = ({ data: [id, samples] }: MessageEvent<[number, Float32Array | string]>) => {
      const request = pending.get(id);
      if (typeof samples === "string") {
        broken = true;
        request?.reject(samples);
      } else request?.resolve(samples);
      pending.delete(id);
    };
    workerThread.postMessage([base, tracks]);
    return workerThread;
  }
  const sound = reader(path => {
    if (!Object.hasOwn(tracks, path)) return;
    const track = tracks[path];
    if (typeof track === "string") throw new Error(track);
    return { track, window: index => new Promise<Float32Array>((resolve, reject) => {
      if (failed) return reject(failed);
      thread ??= open();
      const id = ++serial;
      pending.set(id, { resolve, reject });
      thread.postMessage([id, path, index]);
    }) };
  });
  function close() {
    thread?.terminate();
    thread = undefined;
    failed = "";
    broken = false;
    pending.clear();
  }
  return { sound, close, restart() { if (failed || broken || pending.size) close(); } };
}
