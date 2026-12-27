import { readFileSync } from "node:fs";
import { dirname, join, sep } from "node:path";

export interface Places { readonly libraries: string | null; readonly linked?: string | null; readonly apart?: boolean }

const LIBRARY = /^(?:@gemma|(?:\.\.\/)+libraries)\/([^/]+)(\/.+)?$/, OWN = /^@gemma\/core(\/|$)/;
export const CORE = /^@gemma\/core$/;

export function builtIn(path: string, libraries: string) {
  const [, name = "", file] = path.match(LIBRARY) ?? [];
  const dir = join(libraries, name);
  const { exports } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as { readonly exports?: string | Record<string, unknown> };
  const key = file ? "." + file : ".";
  const target = typeof exports === "string" ? key === "." && exports : exports?.[key];
  return Bun.resolveSync(typeof target === "string" ? target : key, dir);
}

export function found(path: string, dir: string, { libraries, linked, apart }: Places) {
  if (!libraries || !LIBRARY.test(path)) return Bun.resolveSync(path, dir);
  const shipped = () => builtIn(path, libraries);
  if (OWN.test(path)) return shipped();
  const near = () => {
    const file = Bun.resolveSync(path, dir);
    if (linked && file.startsWith(linked + sep)) throw Error(`Cannot find module "${path}"`);
    return file;
  };
  const [first, second] = apart ? [shipped, near] : [near, shipped];
  try { return first(); }
  catch (error) {
    try { return second(); }
    catch { throw error; }
  }
}

let busy = false;
export function steer(build: Bun.PluginBuilder, places: () => Places, folder = dirname) {
  build.onResolve({ filter: LIBRARY }, ({ path, importer }) => {
    if (busy || !places().libraries) return;
    busy = true;
    try { return { path: found(path, folder(importer), places()) }; }
    finally { busy = false; }
  });
}
