import { closeSync, createReadStream, fsyncSync, mkdirSync, openSync, readFileSync, renameSync, rmSync, statSync, writeFileSync, writeSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { cacheFolder } from "@gemma/core/internal.ts";

export interface Part { readonly file: string; readonly size: number }
export interface Source extends Part { readonly url: string; readonly sha256: string; readonly patience?: number; readonly pause?: number }
export type Report = (stage: string, done?: number, total?: number) => void;
type Loaded = (have: number, total: number) => void;

export const folder = (...names: string[]) => cacheFolder("onnx", ...names);

const full = "There is not enough disk space for the models";
const locked = (path: string) => `Gemma may not write to ${path}`;

const has = (error: unknown, name: "code" | "status") => error instanceof Error && name in error ? String(Reflect.get(error, name)) : "";

export function make(path: string) {
  try {
    mkdirSync(path, { recursive: true, mode: 0o700 });
  } catch (error) {
    const code = has(error, "code");
    if (code === "ENOSPC" || code === "EDQUOT") throw full;
    throw ["EACCES", "EPERM", "EROFS"].includes(code) ? locked(path) : error;
  }
  return path;
}

export const size = (file: string) => statSync(file, { throwIfNoEntry: false })?.size ?? 0;
export const megabytes = (files: readonly Pick<Part, "size">[]) => files.reduce((sum, { size }) => sum + size, 0) / 1e6;

const unplugged = "The connection failed. The models have to be downloaded once. Check the network and try again.";
const attempts = 4;

async function receive({ url, size: total, part, patience }: { readonly url: string; readonly size: number; readonly part: string; readonly patience: number }, report: Loaded): Promise<{ readonly complete: boolean; readonly sha256: string | null }> {
  const hash = new Bun.CryptoHasher("sha256");
  let have = size(part);
  if (have > total) {
    rmSync(part);
    have = 0;
  }
  if (have) for await (const chunk of createReadStream(part)) hash.update(chunk);
  if (have < total) {
    const stop = new AbortController();
    let timer = setTimeout(() => stop.abort(), patience);
    try {
      const headers = { "accept-encoding": "identity", ...have && { range: `bytes=${have}-` } };
      const response = await fetch(url, { headers, signal: stop.signal });
      if (!response.ok || !response.body) throw Object.assign(Error(), { status: response.status });
      if (have && response.status !== 206) {
        await response.body.cancel();
        rmSync(part);
        return receive({ url, size: total, part, patience }, report);
      }
      const file = openSync(part, "a", 0o600);
      try {
        for await (const chunk of response.body) {
          clearTimeout(timer);
          timer = setTimeout(() => stop.abort(), patience);
          have += chunk.length;
          if (have > total) break;
          for (let at = 0; at < chunk.length;) at += writeSync(file, chunk, at);
          hash.update(chunk);
          report(have, total);
        }
        fsyncSync(file);
      } finally {
        closeSync(file);
      }
    } finally {
      clearTimeout(timer);
    }
  }
  return { complete: have >= total, sha256: have === total ? hash.digest("hex") : null };
}

export async function download({ url, size: total, sha256, file, patience = 30_000, pause = 1000 }: Source, report: Loaded = () => {}) {
  if (size(file) === total) return file;
  make(dirname(file));
  const part = file + ".part";
  let damaged = false;
  for (let attempt = 1; ; attempt++) {
    try {
      const got = await receive({ url, size: total, part, patience }, report);
      if (got.sha256 === sha256) {
        renameSync(part, file);
        return file;
      }
      if (got.complete) {
        rmSync(part, { force: true });
        if (damaged) throw `The download of ${basename(file)} arrived damaged twice. Try again later.`;
        damaged = true;
      }
    } catch (error) {
      if (typeof error === "string") throw error;
      const code = has(error, "code"), status = Number(has(error, "status"));
      if (code === "ENOSPC" || code === "EDQUOT") throw `${full}. They need ${Math.max(1, Math.round((total - size(part)) / 1e6))} MB more.`;
      if (code === "EACCES" || code === "EROFS") throw locked(dirname(file));
      if (status && status < 500 && status !== 429) throw `The server no longer offers ${basename(file)} (${status})`;
      if (attempt >= attempts) throw unplugged;
    }
    if (attempt >= 2 * attempts) throw unplugged;
    await Bun.sleep(pause * attempt);
  }
}

export function unpack(archive: string, wanted: (name: string) => boolean, target: string) {
  const data = Bun.gunzipSync(readFileSync(archive)), text = (at: number, length: number) => Buffer.from(data.buffer, data.byteOffset + at, length).toString().replace(/\0.*$/s, "");
  const fresh = make(target + ".part");
  for (let at = 0; at + 512 <= data.length && data[at];) {
    const name = [text(at + 345, 155), text(at, 100)].filter(Boolean).join("/"), length = parseInt(text(at + 124, 12), 8);
    if (wanted(name)) writeFileSync(join(fresh, basename(name)), data.subarray(at + 512, at + 512 + length), { mode: 0o600 });
    at += 512 + Math.ceil(length / 512) * 512;
  }
  rmSync(target, { recursive: true, force: true });
  renameSync(fresh, target);
}

export async function turn(waiting = () => {}, path = folder()) {
  const { Database } = await import("bun:sqlite"), lock = new Database(join(make(path), "turn.sqlite"));
  lock.exec("PRAGMA busy_timeout = 0");
  for (;;) {
    try {
      lock.exec("BEGIN EXCLUSIVE");
      return () => lock.close();
    } catch (error) {
      if (!has(error, "code").startsWith("SQLITE_BUSY")) throw error;
      waiting();
      await Bun.sleep(150);
    }
  }
}
