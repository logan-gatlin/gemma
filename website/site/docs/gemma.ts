import type { Commands } from "./engine/api.js";
import { bridge } from "./engine/bridge.js";
import { width } from "./engine/width.js";

const stand = () => { throw new Error("This engine only answers what needs no graph."); };
const decoder = new TextDecoder();
let engine: ReturnType<typeof bridge>, coming: Promise<void> | undefined;

export const ready = () => coming ??= (async () => {
  const page = { open: stand, close: stand, exchange: stand, parts: stand, size: stand, take: stand, width: (at: number, size: number, font: number, weight: number, family: number) => width(decoder.decode(engine.bytes(at, size)), font, weight, family) };
  const imports = { page }, load = () => fetch(new URL("../engine/gemma.wasm", import.meta.url));
  let made;
  try { made = await WebAssembly.instantiateStreaming(load(), imports); } catch { made = await WebAssembly.instantiate(await (await load()).arrayBuffer(), imports); }
  engine = bridge(made.instance);
})();

export function ask<K extends keyof Commands>(name: K, ...given: Parameters<Commands[K]>) {
  return engine ? engine.send(name, ...given) : null;
}
