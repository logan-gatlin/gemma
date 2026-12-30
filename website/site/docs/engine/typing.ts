import type { Files, Signatures } from "./api.js";

export interface Sources { files: Files; entries: Files }
export interface Checked { files: Files; signatures: Signatures; lines: Record<string, number[]> }
export interface Problem { file: string; line?: number; message: string }
export type Reply = { data: Checked } | { problem: Problem };

export function sources(files: Files): Sources {
  const scripts: Files = {}, entries: Files = {};
  for (const [file, code] of Object.entries(files)) {
    if (/\.[jt]s$/.test(file)) scripts[file] = code;
    const node = /^([^/]+)\.[jt]s$/.exec(file);
    if (node) entries[node[1]] = file;
    const library = /^libraries\/([^/]+)\/package.json$/.exec(file);
    if (library) for (const [name, path] of Object.entries<string>(JSON.parse(code).gemma?.nodes ?? {}))
      entries[library[1] + "#" + name] = "libraries/" + library[1] + "/" + path.replace(/^\.\//, "");
  }
  return { files: scripts, entries };
}
