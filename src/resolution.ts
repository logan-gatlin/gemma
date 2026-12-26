import { readFileSync } from "node:fs";
import { join, sep } from "node:path";

export const LIBRARY = /^(?:@gemma|(?:\.\.\/)+libraries)\/(?!core$)([^/]+)(\/.+)?$/;

export function near(path: string, dir: string, linked?: string | null) {
  const found = Bun.resolveSync(path, dir);
  if (linked && found.startsWith(linked + sep)) throw Error(`Cannot find module "${path}"`);
  return found;
}

export function builtIn(path: string, libraries: string) {
  const [, name = "", file] = path.match(LIBRARY) ?? [];
  const dir = join(libraries, name);
  const { exports } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as { readonly exports?: string | Record<string, unknown> };
  const key = file ? "." + file : ".";
  const target = typeof exports === "string" ? key === "." && exports : exports?.[key];
  return Bun.resolveSync(typeof target === "string" ? target : key, dir);
}

export function library(path: string, dir: string, libraries: string, linked?: string | null, apart = false) {
  const ways = [() => near(path, dir, linked), () => builtIn(path, libraries)];
  const [first, second] = apart ? ways.reverse() : ways;
  try { return first(); }
  catch (error) {
    try { return second(); }
    catch { throw error; }
  }
}
