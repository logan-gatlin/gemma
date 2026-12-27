import { existsSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { at, families, text } from "./kinds.js";
import { gathered, kit, lacking, scripts, toolkit, wasm } from "./kit.js";

function reached(from) {
  const found = new Set([from]);
  for (const file of found) for (const [, to] of text(at(file)).matchAll(/^(?:import|export|\}) (?!type ).*?"(\.[^"]+\.[jt]s)";$/gm)) if (existsSync(at(dirname(file), to))) found.add(join(dirname(file), to));
  return [...found];
}

const shipped = [...families, { id: "ui" }];
let made, stamp;
export function engine(files) {
  const wrong = lacking();
  if (!existsSync(wasm)) return [wrong];
  files.set("engine/gemma.wasm", { from: wasm });
  const code = [...new Set([...scripts("src"), ...reached("src/bun.ts")])], own = [...code, ...toolkit], now = [...own, "src/bun/mod.rs", "target/website-engine/gemma_page.wasm"].map(file => statSync(at(file)).mtimeMs).join();
  if (now !== stamp) {
    const { ui, plain, prelude } = kit();
    const { "src/bun.ts": host, ...rest } = gathered(code);
    made = { files: rest, plain, prelude, toolkit: `export default function (current\n) {\n${ui}\n}\n`, endless: /const ENDLESS: &str = "([^"]+)"/.exec(text(at("src/bun/mod.rs")))[1], libraries: Object.fromEntries(shipped.map(({ id, nodes }) => [id, { nodes, exports: JSON.parse(text(at("libraries", id, "package.json"))).exports ?? {} }])) };
    stamp = now;
  }
  for (const [file, script] of Object.entries(gathered(["page/facts.ts", "page/gpu.ts", "page/shims.ts", "page/stand.ts", "src/reach.ts"]))) files.set(file.replace(/ts$/, "js"), { text: script.replace(/(from "\.\/\w+)\.(?:ts|json)"/g, "$1.js\"") });
  files.set("page/keys.js", { text: `export default ${text(at("page/keys.json"))}` });
  files.set("engine/engine.json", { text: JSON.stringify(made) });
  for (const { id } of shipped) {
    const library = gathered(scripts(`libraries/${id}`));
    files.set(`engine/library-${id}.json`, { text: JSON.stringify(library) });
    for (const [, inner] of Object.values(library).join("\n").matchAll(/new URL\("\.\/([^"]+\.(?:ttf|bin|json|onnx))"/g)) if (existsSync(at("libraries", id, inner))) files.set(`engine/libraries/${id}/${inner}`, { from: at("libraries", id, inner) });
  }
  if (existsSync(at("libraries/graphics/fonts"))) for (const font of readdirSync(at("libraries/graphics/fonts"))) files.set(`engine/libraries/graphics/fonts/${font}`, { from: at("libraries/graphics/fonts", font) });
  return wrong ? [wrong] : [];
}
