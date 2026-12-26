import { existsSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { at, families, text } from "./kinds.js";
import { gathered, kit, lacking, scripts, toolkit, wasm } from "./kit.js";
import { partsOf } from "../../page/parts.ts";

function reached(from) {
  const found = new Set([from]);
  for (const file of found) for (const [, to] of text(at(file)).matchAll(/^(?:import|export|\}) (?!type ).*?"(\.[^"]+\.[jt]s)";$/gm)) if (existsSync(at(dirname(file), to))) found.add(join(dirname(file), to));
  return [...found];
}

let made, stamp;
export function engine(files) {
  const wrong = lacking();
  if (!existsSync(wasm)) return [wrong];
  files.set("engine/gemma.wasm", { from: wasm });
  const code = [...new Set([...scripts("src"), ...reached("src/bun.ts")])], own = [...code, ...toolkit], now = [...own, "src/bun/mod.rs", "target/website-engine/gemma_page.wasm"].map(file => statSync(at(file)).mtimeMs).join();
  if (now !== stamp) {
    const { ui, plain, prelude } = kit();
    const { "src/bun.ts": host, ...rest } = gathered(code), parts = partsOf(host);
    made = { files: rest, parts, plain, prelude, toolkit: `export default function (currentMotion\n) {\n${ui}\n}\n`, endless: /const ENDLESS: &str = "([^"]+)"/.exec(text(at("src/bun/mod.rs")))[1], libraries: Object.fromEntries(families.map(({ id, nodes }) => [id, { nodes, exports: JSON.parse(text(at("libraries", id, "package.json"))).exports ?? {} }])) };
    stamp = now;
  }
  for (const [file, script] of Object.entries(gathered(["gpu", "shims", "stand"].map(name => `page/${name}.ts`)))) files.set(file.replace(/ts$/, "js"), { text: script.replace(/(from "\.\/\w+)\.ts"/g, "$1.js\"") });
  files.set("engine/engine.json", { text: JSON.stringify(made) });
  for (const { id } of families) {
    files.set(`engine/library-${id}.json`, { text: JSON.stringify(gathered(scripts(`libraries/${id}`))) });
    for (const [, inner] of Object.values(gathered(scripts(`libraries/${id}`))).join("\n").matchAll(/new URL\("\.\/([^"]+\.(?:ttf|bin|json|onnx))"/g)) if (existsSync(at("libraries", id, inner))) files.set(`engine/libraries/${id}/${inner}`, { from: at("libraries", id, inner) });
  }
  if (existsSync(at("libraries/graphics/fonts"))) for (const font of readdirSync(at("libraries/graphics/fonts"))) files.set(`engine/libraries/graphics/fonts/${font}`, { from: at("libraries/graphics/fonts", font) });
  return wrong ? [wrong] : [];
}
