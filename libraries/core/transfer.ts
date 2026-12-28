import { createReadStream, lstatSync, promises } from "node:fs";
import { basename, dirname, join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { cacheFolder } from "./internal.ts";

export interface Part { readonly file: string; readonly size: number }
export type Source = Part & {
  readonly url: string; readonly resume: boolean; readonly patience?: number; readonly pause?: number;
} & ({ readonly sha256: string } | { readonly blob: string });
interface Web { readonly url: string; readonly file: string; readonly most: number; readonly answers: string; readonly stop: AbortController }

export const cached = (file: string, size?: number) => {
  const found = lstatSync(file, { throwIfNoEntry: false });
  return found?.isFile() && (size === undefined || found.size === size);
};

export const digest = (text: string) => new Bun.CryptoHasher("sha256").update(text).digest("hex");

export function origin(address: string, url: URL) {
  const name = basename(url.pathname) || url.host, { host } = url, from = (host + dirname(url.pathname)).replace(/\/$/, "");
  return { address, name, host, from, label: `${name} from ${from}`, path: cacheFolder("downloads", digest(address), name) };
}

async function prepare(folder: string, resume: boolean) {
  await promises.mkdir(folder, { recursive: true, mode: 0o700 });
  if (resume) return;
  for (const old of await promises.readdir(folder)) if (/^\.gemma-[a-f0-9-]{36}$/.test(old)) {
    const path = join(folder, old), age = Date.now() - (lstatSync(path, { throwIfNoEntry: false })?.mtimeMs ?? Infinity);
    if (age > day) await promises.rm(path, { force: true });
  }
}

const unplugged = "The connection failed. The models have to be downloaded once. Check the network and try again.";
const attempts = 4, day = 864e5;

export function download(stop = new AbortController(), patience = 30_000) {
  const { signal } = stop, late = setTimeout(() => stop.abort(), patience);
  const close = () => { clearTimeout(late); stop.abort(); };
  const stir = () => late.refresh();
  async function from(url: string, have: number, extra?: Record<string, string>) {
    signal.throwIfAborted();
    const headers = { ...extra, "accept-encoding": "identity", ...have && { range: `bytes=${have}-` } };
    const answer = await fetch(url, { headers, signal });
    const range = answer.headers.get("content-range");
    const resumed = answer.status === 206 && (range === null || range.startsWith(`bytes ${have}-`));
    async function write(file: promises.FileHandle, most = Infinity, wrote?: (bytes: Uint8Array, size: number) => void) {
      let size = resumed ? have : 0;
      for await (const bytes of answer.body ?? []) {
        signal.throwIfAborted();
        stir();
        if ((size += bytes.length) > most) break;
        await file.writeFile(bytes);
        wrote?.(bytes, size);
      }
      await file.sync();
      return size;
    }
    return { answer, resumed, write };
  }
  return { from, stir, close };
}

export async function transfer(source: Source | Web, progress?: (have: number) => void, signal?: AbortSignal) {
  const { file, url } = source, name = basename(file), folder = dirname(file), model = "most" in source ? null : source;
  const expected = model && ("blob" in model ? model.blob : model.sha256);
  if (cached(file, model?.size)) return { path: file };
  const part = model?.resume ? file + ".part" : join(folder, ".gemma-" + crypto.randomUUID());
  let damaged = false;
  for (let attempt = 1; ; attempt++) {
    signal?.throwIfAborted();
    const stop = "stop" in source ? source.stop : new AbortController();
    const cancelled = () => stop.abort();
    signal?.addEventListener("abort", cancelled);
    const stream = download(stop, model?.patience);
    let have = 0, total = model?.size, begun = false, created = false;
    try {
      const hash = model && ("blob" in model ? new Bun.CryptoHasher("sha1").update(`blob ${model.size}\0`) : new Bun.CryptoHasher("sha256"));
      if (model?.resume && hash) {
        const old = lstatSync(part, { throwIfNoEntry: false });
        if (old && (!old.isFile() || old.nlink > 1 || old.size > model.size)) await promises.rm(part);
        else if (old) {
          have = old.size;
          for await (const bytes of createReadStream(part, { signal })) { stream.stir(); hash.update(bytes); }
        }
      }
      if (have !== total) {
        const { answer, resumed, write } = await stream.from(url, have);
        const { ok, status, body, headers: reply } = answer;
        if (!ok || !body || !have && status === 206) {
          if (!model) throw `${new URL(url).host} doesn't give ${name} (${status})`;
          if (status < 500 && status !== 429) throw `The server no longer offers ${name} (${status})`;
          throw Error();
        }
        if (have && !resumed) { await promises.rm(part); continue; }
        if ("most" in source) {
          if (reply.has("content-length") && !reply.has("content-encoding")) total = Number(reply.get("content-length"));
          if ((total ?? Infinity) > source.most) {
            const said = source.answers && await promises.readFile(source.answers, "latin1").catch(() => "");
            if (said !== "yes") return { size: total ?? null, refused: said === "no" };
          }
        }
        begun = true;
        await prepare(folder, !!model?.resume);
        const draft = await promises.open(part, model?.resume ? "a" : "wx", 0o600);
        created = true;
        try {
          have = await write(draft, total, (bytes, size) => {
            have = size;
            hash?.update(bytes);
            progress?.(have);
          });
        } finally { await draft.close(); }
      }
      stop.signal.throwIfAborted();
      if ((total === undefined || have === total) && (!hash || hash.digest("hex") === expected)) {
        await promises.rename(part, file);
        created = false;
        return { path: file };
      }
      if (!model) throw Error();
      if (have >= model.size) {
        await promises.rm(part, { force: true });
        if (damaged) throw `The download of ${name} arrived damaged twice. Try again later.`;
        damaged = true;
      }
    } catch (error) {
      signal?.throwIfAborted();
      if (typeof error === "string") throw error;
      const { code } = error as NodeJS.ErrnoException;
      if (code === "ENOSPC" || code === "EDQUOT") throw model ? `There is not enough disk space for the models. They need ${Math.max(1, Math.round((model.size - have) / 1e6))} MB more.` : `The disk is full: ${name}`;
      if (code === "EACCES" || code === "EROFS" || code === "EPERM") throw `Gemma may not write to ${folder}`;
      if (!model) throw begun ? `${name} came only in part. Try it again.` : `${new URL(url).host} can't be reached`;
      if (attempt >= attempts) throw unplugged;
    } finally {
      signal?.removeEventListener("abort", cancelled);
      stream.close();
      if (created && !model?.resume) await promises.rm(part, { force: true });
    }
    if (attempt >= 2 * attempts) throw unplugged;
    await pause((model.pause ?? 1000) * attempt, undefined, { signal });
  }
}
