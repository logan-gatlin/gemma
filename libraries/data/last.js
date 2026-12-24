import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";

const caches = {
  darwin: () => join(homedir(), "Library", "Caches"),
  win32: () => process.env.LOCALAPPDATA || join(homedir(), "AppData", "Local"),
}[process.platform] ?? (() => isAbsolute(process.env.XDG_CACHE_HOME ?? "") ? process.env.XDG_CACHE_HOME : join(homedir(), ".cache"));

const most = { files: 200, bytes: 200e6 }, folder = () => join(caches(), "gemma", "texts");
const fileOf = source => join(folder(), new Bun.CryptoHasher("sha256").update(source).digest("hex"));

export function recall(source) {
  try {
    const file = fileOf(source);
    return { text: readFileSync(file, "utf8"), at: statSync(file).mtimeMs };
  } catch {
    return null;
  }
}

export function remember(source, text) {
  try {
    mkdirSync(folder(), { recursive: true, mode: 0o700 });
    const file = fileOf(source), part = `${file}.${process.pid}`;
    writeFileSync(part, text, { mode: 0o600 });
    renameSync(part, file);
    const files = readdirSync(folder()).map(name => join(folder(), name)).map(file => ({ file, ...statSync(file, { throwIfNoEntry: false }) }));
    let bytes = 0;
    files.sort((a, b) => b.mtimeMs - a.mtimeMs).forEach(({ file, size = 0 }, i) => {
      bytes += size;
      if (i >= most.files || bytes > most.bytes && i) rmSync(file, { force: true });
    });
  } catch (error) {
    console.error(error);
  }
}
