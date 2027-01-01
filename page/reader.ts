import sound, { forget, type Answer, type Port, type Source } from "../src/sound.ts";
import type { Track } from "./decoder.ts";

export interface Library { readonly reader: string; readonly worker: string; readonly tracks: Readonly<Record<string, Track | string>> }
export interface File extends Pick<Port, "window"> { readonly track: Track }

export function reader(find: (path: string) => File | undefined) {
  const source: Source = (_, name) => {
    const file = find(name);
    if (!file) throw new Error("The page does not include this sound: " + name);
    const { rate, frames, seconds, chunk, guard, warning } = file.track;
    return { facts: { rate, frames, seconds, chunk, guard, warning: warning ?? undefined }, window: file.window };
  };
  const made: typeof sound = api => sound({ ...api, source });
  return { sound: made, close: () => forget(source) };
}

export function library({ tracks, worker }: Library, base: string) {
  const orders: (readonly [path: string, ...Parameters<Port["window"]>])[] = [];
  let thread: Worker | undefined, broken = false, revision = 0;
  function stop(error = "The sound reader stopped") {
    thread?.terminate();
    thread = undefined;
    broken = false;
    for (const [, , give] of orders.splice(0)) give({ error, again: true });
  }
  function start() {
    const own = thread = new Worker(new URL(worker, base), { type: "module" });
    own.onerror = ({ message }) => { if (thread === own) stop(message || undefined); };
    own.onmessage = ({ data }: MessageEvent<Answer>) => {
      if (thread !== own) return;
      broken ||= !!data.error && !data.again;
      orders.shift()![2](data);
      next();
    };
    own.postMessage([base, tracks]);
    return own;
  }
  function next() {
    for (; orders.length; orders.shift()) {
      const [path, pick] = orders[0], index = pick();
      if (index === undefined) continue;
      try { (thread ?? start()).postMessage([path, index]); } catch (error) { stop(String(error)); }
      return;
    }
  }
  const { sound, close } = reader(path => {
    if (!Object.hasOwn(tracks, path)) return;
    const track = tracks[path];
    if (typeof track === "string") throw new Error(track);
    return { track, window(pick, give) { if (orders.push([path, pick, give]) === 1) next(); } };
  });
  const made: typeof sound = api => sound({ ...api, stamp: () => String(revision) });
  return {
    sound: made,
    update(next: Library) {
      if (worker === next.worker && JSON.stringify(tracks) === JSON.stringify(next.tracks)) return;
      stop();
      close();
      revision++;
      tracks = next.tracks;
      worker = next.worker;
    },
    restart() { if (broken || orders.length) stop(); },
    close() {
      stop();
      close();
    },
  };
}
