import { existsSync, readdirSync, readFileSync } from "node:fs";
import { at, text } from "./kinds.js";

export const wasm = at("target/website-engine/gemma_page.wasm");
export const scripts = folder => readdirSync(at(folder)).filter(file => file.endsWith(".js")).map(file => `${folder}/${file}`);
export const gathered = files => Object.fromEntries(files.map(file => [file, text(at(file))]));
export const toolkit = [...scripts("ui"), "ui/order.json"];
const sources = at("target/website-engine/sources"), sum = file => new Bun.CryptoHasher("sha256").update(readFileSync(file)).digest("hex");

export function lacking() {
  if (!existsSync(wasm)) return "The engine for the docs is not built yet: just website-engine";
  const old = !existsSync(sources) || text(sources).trim().split("\n").map(line => line.split("  ")).some(([known, file]) => !existsSync(at(file)) || sum(at(file)) !== known);
  return old ? "The engine for the docs is older than the code: just website-engine" : undefined;
}

export function kit() {
  const stand = () => { throw new Error("The engine is not here"); };
  const { exports } = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(wasm)), { page: Object.fromEntries(["open", "close", "exchange", "parts", "size", "take", "width"].map(name => [name, stand])) });
  const line = new TextEncoder().encode(JSON.stringify(["kit", gathered([...toolkit, "libraries/core/index.js", "src/prelude.js"])])), place = exports.room(line.length);
  new Uint8Array(exports.memory.buffer, place, line.length).set(line);
  const answer = exports.ask(place, line.length), [good, value] = JSON.parse(new TextDecoder().decode(new Uint8Array(exports.memory.buffer, answer, exports.answered())));
  if (!good) throw new Error(value);
  return value;
}
