import type { Answer } from "../src/sound.ts";
import { decoder, type Track } from "./decoder.ts";
import type { Library } from "./reader.ts";

class Refused extends Error {}
const patience = 10_000;
function refused(status: number, what: string) {
  const reason = `${what} (${status})`;
  return status === 408 || status === 429 || status >= 500 ? new Refused(reason) : new Error(reason);
}

function ranges(url: string, size: number) {
  const span = 131072, blocks = new Map<number, Uint8Array>();
  let whole: Uint8Array | undefined;
  return (at: number, into: Uint8Array) => {
    for (let offset = 0; offset < into.length;) {
      if (whole) return into.set(whole.subarray(at, at + into.length - offset), offset);
      const start = at - at % span, end = Math.min(start + span, size);
      let bytes = blocks.get(start);
      if (!bytes) {
        const get = (range: boolean) => {
          const request = new XMLHttpRequest();
          request.open("GET", url, false);
          request.responseType = "arraybuffer";
          request.timeout = patience;
          if (range) request.setRequestHeader("Range", `bytes=${start}-${end - 1}`);
          try { request.send(); } catch { throw new Refused("The server did not answer"); }
          return request;
        };
        const request = get(true), range = request.getResponseHeader("Content-Range");
        bytes = new Uint8Array(request.response);
        if (request.status !== 206 || bytes.length !== end - start || range && range !== `bytes ${start}-${end - 1}/${size}`) {
          const full = request.status === 206 || request.status === 416 ? get(false) : request;
          if (full.status !== 200) throw refused(full.status, "The server did not return this sound");
          if (full.response.byteLength !== size) throw new Error("The server returned another file for this sound");
          whole = new Uint8Array(full.response);
          blocks.clear();
          continue;
        }
      }
      blocks.delete(start);
      blocks.set(start, bytes);
      if (blocks.size > 8) blocks.delete(blocks.keys().next().value!);
      const count = Math.min(end - at, into.length - offset);
      into.set(bytes.subarray(at - start, at - start + count), offset);
      at += count;
      offset += count;
    }
  };
}

interface File { readonly read: ReturnType<typeof ranges>; window?: ReturnType<typeof decoder>; reason?: string }
const modules = new Map<string, Promise<WebAssembly.Module>>(), files = new Map<string, File>();
let base: string, tracks: Library["tracks"];
async function fetched(name: string) {
  const failure = "The sound decoder could not be loaded", fail = () => { throw new Refused(failure); };
  const answer = await fetch(new URL(name, base), { signal: AbortSignal.timeout(6 * patience) }).catch(fail);
  if (!answer.ok) throw refused(answer.status, failure);
  const file = await answer.blob().catch(fail);
  try {
    return await WebAssembly.compile(await new Response(file.stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
  } catch { throw new Error("The server returned another file for the sound decoder"); }
}
function load(name: string) {
  let module = modules.get(name);
  if (!module) modules.set(name, module = fetched(name).catch(error => {
    if (error instanceof Refused) modules.delete(name);
    throw error;
  }));
  return module;
}
const late = () => new Promise<never>((_, fail) => setTimeout(fail, patience, new Refused("The server did not answer")));
async function answer(track: Track, index: number): Promise<Answer> {
  let file = files.get(track.file);
  if (!file) files.set(track.file, file = { read: ranges(new URL(encodeURIComponent(track.file), base).href, track.size) });
  if (file.reason !== undefined) return { error: file.reason };
  try {
    file.window ??= decoder(await Promise.race([load(track.decoder), late()]), track, file.read);
    return { samples: file.window(index) };
  } catch (error) {
    file.window = undefined;
    const reason = error instanceof Error ? error.message : String(error);
    if (error instanceof Refused) return { error: reason, again: true };
    return { error: file.reason = reason };
  }
}
onmessage = async ({ data }: MessageEvent<[string, Library["tracks"] | number]>) => {
  const [first, second] = data;
  if (typeof second !== "number") {
    [base, tracks] = [first, second];
    return;
  }
  const said = await answer(tracks[first] as Track, second);
  postMessage(said, { transfer: said.samples ? [said.samples.buffer] : [] });
};
