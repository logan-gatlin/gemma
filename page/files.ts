import { decoder, type Track } from "./decoder.ts";
import type { Library } from "./reader.ts";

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
          if (range) request.setRequestHeader("Range", `bytes=${start}-${end - 1}`);
          request.send();
          return request;
        };
        const request = get(true), range = request.getResponseHeader("Content-Range");
        bytes = new Uint8Array(request.response);
        if (request.status !== 206 || bytes.length !== end - start || range && range !== `bytes ${start}-${end - 1}/${size}`) {
          const full = request.status === 200 ? request : get(false);
          if (full.status !== 200 || full.response?.byteLength !== size) throw new Error("The server did not return the requested sound");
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

const modules = new Map<string, Promise<WebAssembly.Module>>(), files = new Map<string, Promise<ReturnType<typeof decoder>> | string>();
let base: string, tracks: Library["tracks"];
async function open(track: Track) {
  const { decoder: name, file, size } = track;
  let module = modules.get(name);
  if (!module) {
    modules.set(name, module = fetch(new URL(name, base)).then(async answer => {
      if (!answer.ok || !answer.body) throw new Error("The sound decoder could not be loaded");
      return WebAssembly.compile(await new Response(answer.body.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
    }));
    module.catch(() => modules.delete(name));
  }
  return decoder(await module, track, ranges(new URL(encodeURIComponent(file), base).href, size));
}
onmessage = async ({ data }: MessageEvent<[string, Library["tracks"]] | [number, string, number]>) => {
  if (data.length === 2) {
    [base, tracks] = data;
    return;
  }
  const [id, path, index] = data, track = tracks[path];
  if (typeof track === "string") return postMessage([id, track]);
  try {
    let read = files.get(track.file);
    if (typeof read === "string") return postMessage([id, read]);
    if (!read) files.set(track.file, read = open(track));
    const window = await read;
    if (files.get(track.file) !== read) return postMessage([id, files.get(track.file)]);
    const samples = window(index);
    postMessage([id, samples], { transfer: [samples.buffer] });
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    files.set(track.file, reason);
    postMessage([id, reason]);
  }
};
