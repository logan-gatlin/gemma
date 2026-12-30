import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { at, families, read, text } from "./kinds.js";

const out = at("target/website-engine"), folder = at("libraries");
const tools = dirname(Bun.resolveSync("typescript6/package.json", import.meta.dir));
const files = new Set(["core", "ui", ...families.map(({ id }) => id)].flatMap(id => {
  const { exports = {} } = read(at("libraries", id, "package.json"));
  return Object.values(exports).map(path => join(id, path));
}));
const declarations = {};
for (const file of files) {
  const code = text(join(folder, file));
  declarations["/types/@gemma/" + file] = code;
  for (const [, name] of code.matchAll(/(?:from |import\()["']((?:\.|@gemma\/)[^"']+\.[jt]s)["']/g)) {
    const path = name.startsWith("@gemma/") ? name.slice(7) : join(dirname(file), name);
    if (existsSync(join(folder, path))) files.add(path);
  }
}
const standard = new Set(["esnext", "webworker"]);
for (const name of standard) {
  const file = "lib." + name.toLowerCase() + ".d.ts", code = text(join(tools, "lib", file));
  for (const [, need] of code.matchAll(/<reference lib="([^"]+)"/g)) standard.add(need);
  const types = code.replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "").trim();
  if (types) declarations["/types/" + file] = types;
}
mkdirSync(out, { recursive: true });
const adapter = resolve(import.meta.dir, "../check/compiler.js");
const result = await Bun.build({
  entrypoints: [at("website/check/worker.ts")], target: "browser", minify: true, external: ["node:inspector"],
  plugins: [{ name: "reader", setup(build) { build.onResolve({ filter: /^typescript\/(async|ast)$/ }, () => ({ path: adapter })); } }],
  define: { LIBRARIES: JSON.stringify(declarations), __dirname: '"/types"', __filename: '"/types/typescript.js"' },
});
if (!result.success) throw new AggregateError(result.logs);
writeFileSync(join(out, "checker.js"), await result.outputs[0].text());
writeFileSync(join(out, "typescript.txt"), ["LICENSE.txt", "ThirdPartyNoticeText.txt"].map(file => text(join(tools, file))).join("\n\n"));
