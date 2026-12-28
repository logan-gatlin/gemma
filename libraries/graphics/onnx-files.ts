import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { cacheFolder } from "@gemma/core/internal.ts";
import type { Part } from "@gemma/core/transfer.ts";
export type { Part, Source } from "@gemma/core/transfer.ts";
export type Report = (stage: string, done?: number, total?: number) => void;

export const folder = (...names: string[]) => cacheFolder("onnx", ...names);

const full = "There is not enough disk space for the models";
const locked = (path: string) => `Gemma may not write to ${path}`;

const codeOf = (error: unknown) => String((error as NodeJS.ErrnoException).code);

export function make(path: string) {
  try {
    mkdirSync(path, { recursive: true, mode: 0o700 });
  } catch (error) {
    const code = codeOf(error);
    if (code === "ENOSPC" || code === "EDQUOT") throw full;
    throw ["EACCES", "EPERM", "EROFS"].includes(code) ? locked(path) : error;
  }
  return path;
}

export const megabytes = (files: readonly Pick<Part, "size">[]) => files.reduce((sum, { size }) => sum + size, 0) / 1e6;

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

export async function turn(waiting = () => {}, file?: string, signal?: AbortSignal) {
  const path = file ? join(make(folder("locks")), basename(file) + ".sqlite") : join(make(folder()), "turn.sqlite");
  const { Database } = await import("bun:sqlite"), lock = new Database(path);
  lock.exec("PRAGMA busy_timeout = 0");
  try {
    for (;;) {
      signal?.throwIfAborted();
      try {
        lock.exec("BEGIN EXCLUSIVE");
        return () => lock.close();
      } catch (error) {
        if (!codeOf(error).startsWith("SQLITE_BUSY")) throw error;
        waiting();
        await Bun.sleep(150);
      }
    }
  } catch (error) {
    lock.close();
    throw error;
  }
}
