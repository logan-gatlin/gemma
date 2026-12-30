import { statSync } from "node:fs";
import { API } from "typescript/async";
import { readNode, NodeError } from "../../reader/index.ts";
import { programFor } from "../../reader/program.ts";
import { sources } from "../site/docs/engine/typing.ts";
import { at, root } from "./kinds.js";

const worker = at("target/website-engine/checker.js");
const cache = new Map();
let queue = Promise.resolve(), stamp;

async function compare({ files, entries }, version) {
  const { check } = await import(worker + "?v=" + version);
  const result = await check({ files, entries });
  if (result.problem) {
    const { file, line, message } = result.problem;
    throw new Error(file + (line ? ":" + line : "") + " " + message);
  }
  const api = new API(), path = file => at("target/website-engine/example", file);
  try {
    const overlay = Object.fromEntries(Object.entries(files).map(([file, code]) => [path(file), code]));
    const roots = Object.keys(overlay);
    const { source, checker } = await programFor(api, root, roots, overlay, roots.some(file => file.endsWith(".ts")));
    for (const [kind, file] of Object.entries(entries)) {
      const seven = await readNode(await source(path(file)), checker), six = result.data.signatures[kind];
      if (JSON.stringify(seven) !== JSON.stringify(six))
        throw new Error(file + " gives different node types in TypeScript 7 and 6.\n" + JSON.stringify(seven) + "\n" + JSON.stringify(six));
      result.data.signatures[kind] = seven;
    }
    return result.data;
  } catch (error) {
    if (error instanceof NodeError) throw new Error(error.file + ":" + error.line + " " + error.message);
    throw error;
  } finally {
    await api.close();
  }
}

export function verified(files) {
  const project = sources(files);
  if (!Object.keys(project.files).length) return;
  const version = statSync(worker).mtimeMs;
  if (version !== stamp) { cache.clear(); stamp = version; }
  const key = JSON.stringify(project);
  if (!cache.has(key)) {
    const task = queue.then(() => compare(project, version));
    queue = task.catch(() => {});
    cache.set(key, task);
  }
  return cache.get(key);
}
