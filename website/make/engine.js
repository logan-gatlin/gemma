import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { cut } from "../site/docs/engine/script.js";
import { at, families, text } from "./kinds.js";

const wasm = at("target/website-engine/gemma_page.wasm");
const scripts = folder => readdirSync(at(folder)).filter(file => file.endsWith(".js")).map(file => `${folder}/${file}`);
const gathered = files => Object.fromEntries(files.map(file => [file, text(at(file))]));

function ask(bytes, ...request) {
  const stand = () => { throw new Error("The engine is not here"); };
  const { exports } = new WebAssembly.Instance(new WebAssembly.Module(bytes), { page: Object.fromEntries(["open", "close", "exchange", "parts", "size", "take", "width"].map(name => [name, stand])) });
  const line = new TextEncoder().encode(JSON.stringify(request)), place = exports.room(line.length);
  new Uint8Array(exports.memory.buffer, place, line.length).set(line);
  const answer = exports.ask(place, line.length), [good, value] = JSON.parse(new TextDecoder().decode(new Uint8Array(exports.memory.buffer, answer, exports.answered())));
  if (!good) throw new Error(value);
  return value;
}

function telling(source) {
  const parts = ["LATE", "moves", "clean", "seconds", "explain", "Retold", "Refused"].map(name => {
    const { from, to } = cut(source, name);
    return source.slice(from, to);
  });
  return `import { join, sep } from "node:path";\nconst budget = 2000, here = () => "gemma/";\n${parts.join("\n")}\nexport { Refused, Retold, explain, seconds };\n`;
}

let made, stamp;
export function engine(files) {
  if (!existsSync(wasm)) return console.log("The engine for the docs is not built yet: just website-engine");
  files.set("engine/gemma.wasm", { from: wasm });
  const own = [...scripts("src"), ...scripts("ui"), "ui/order.json", "libraries/core/index.js"], now = [...own, "src/bun/mod.rs", "target/website-engine/gemma_page.wasm"].map(file => statSync(at(file)).mtimeMs).join();
  if (now !== stamp) {
    const { ui, plain, prelude } = ask(readFileSync(wasm), "kit", gathered(own));
    const { "src/bun.js": host, ...rest } = gathered([...scripts("src"), "libraries/core/index.js"]);
    made = { files: rest, plain, prelude, toolkit: `export default function (currentMotion\n) {\n${ui}\n}\n`, telling: telling(host), endless: /const ENDLESS: &str = "([^"]+)"/.exec(text(at("src/bun/mod.rs")))[1], libraries: Object.fromEntries(families.map(({ id, nodes }) => [id, { nodes, exports: JSON.parse(text(at("libraries", id, "package.json"))).exports ?? {} }])) };
    stamp = now;
  }
  files.set("engine/engine.json", { text: JSON.stringify(made) });
  for (const { id } of families) {
    files.set(`engine/library-${id}.json`, { text: JSON.stringify(gathered(scripts(`libraries/${id}`))) });
    for (const [, inner] of Object.values(gathered(scripts(`libraries/${id}`))).join("\n").matchAll(/new URL\("\.\/([^"]+\.(?:ttf|bin|json|onnx))"/g)) if (existsSync(at("libraries", id, inner))) files.set(`engine/libraries/${id}/${inner}`, { from: at("libraries", id, inner) });
  }
  if (existsSync(at("libraries/graphics/fonts"))) for (const font of readdirSync(at("libraries/graphics/fonts"))) files.set(`engine/libraries/graphics/fonts/${font}`, { from: at("libraries/graphics/fonts", font) });
}
