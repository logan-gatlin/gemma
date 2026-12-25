import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { kit, lacking } from "../website/make/kit.js";

export const root = resolve(import.meta.dir, "..");
export const text = path => readFileSync(join(root, path), "utf8");
export const read = path => JSON.parse(text(path));

export const core = await import(join(root, "libraries/core/index.js"));

const wrong = lacking();
if (wrong) {
  console.log(wrong);
  process.exit(1);
}
globalThis[Symbol.for("gemma.media")] ??= { mediaError: () => null, nodeError: () => null, glance: () => null };
export const toolkit = Function("currentMotion", kit().ui)(() => null);

const between = (code, from, to) => code.slice(code.indexOf(from), code.indexOf(to, code.indexOf(from)));
export const fields = [...between(text("src/kinds.js"), "definitionKeys", "]").matchAll(/"(\w+)"/g)].map(([, name]) => name);

if (import.meta.main) {
  const { ui, gp, instruments } = toolkit;
  const element = Object.getPrototypeOf(gp.div()), own = proto => Object.getOwnPropertyNames(proto).filter(name => name !== "constructor" && name !== "build");
  console.log("core", Object.keys(core).join(" "));
  console.log("ui", Object.keys(ui).join(" "));
  console.log("gp", Object.keys(gp).join(" "));
  console.log("element", own(element).join(" "));
  console.log("instruments", Object.keys(instruments).join(" "));
  console.log("fields", fields.join(" "));
}
