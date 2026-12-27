import { width } from "./engine/width.js";

const stand = () => { throw new Error("This engine only answers what needs no graph."); };
const encoder = new TextEncoder(), decoder = new TextDecoder();
let exports, coming;

export const ready = () => coming ??= (async () => {
  const imports = { page: Object.fromEntries(["open", "close", "exchange", "parts", "size", "take"].map(name => [name, stand])) }, load = () => fetch(new URL("../engine/gemma.wasm", import.meta.url));
  imports.page.width = (at, size, ...look) => width(decoder.decode(new Uint8Array(exports.memory.buffer, at, size)), ...look);
  let made;
  try { made = await WebAssembly.instantiateStreaming(load(), imports); } catch { made = await WebAssembly.instantiate(await (await load()).arrayBuffer(), imports); }
  ({ instance: { exports } } = made);
})();

export function ask(...given) {
  if (!exports) return null;
  const line = encoder.encode(JSON.stringify(given)), place = exports.room(line.length);
  new Uint8Array(exports.memory.buffer, place, line.length).set(line);
  const answer = exports.ask(place, line.length), [good, value] = JSON.parse(decoder.decode(new Uint8Array(exports.memory.buffer, answer, exports.answered())));
  if (!good) throw new Error(value);
  return value;
}
