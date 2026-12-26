import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { cacheFolder } from "@gemma/core/internal.ts";

const most = { files: 200, bytes: 200e6 }, folder = () => cacheFolder("texts");
const fileOf = (source: string) => join(folder(), new Bun.CryptoHasher("sha256").update(source).digest("hex"));

export function recall(source: string) {
  try {
    const file = fileOf(source);
    return { text: readFileSync(file, "utf8"), at: statSync(file).mtimeMs };
  } catch {
    return null;
  }
}

export function remember(source: string, text: string) {
  try {
    mkdirSync(folder(), { recursive: true, mode: 0o700 });
    const file = fileOf(source), part = `${file}.${process.pid}`;
    writeFileSync(part, text, { mode: 0o600 });
    renameSync(part, file);
    const files = readdirSync(folder()).map(name => join(folder(), name)).map(file => ({ file, ...statSync(file, { throwIfNoEntry: false }) }));
    let bytes = 0;
    files.sort((a, b) => (b.mtimeMs ?? 0) - (a.mtimeMs ?? 0)).forEach(({ file, size = 0 }, i) => {
      bytes += size;
      if (i >= most.files || bytes > most.bytes && i) rmSync(file, { force: true });
    });
  } catch (error) {
    console.error(error);
  }
}
