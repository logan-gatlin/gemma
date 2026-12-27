import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const root = resolve(import.meta.dir, "../..");
export const at = (...path) => join(root, ...path);
export const out = process.env.GEMMA_OUT ? resolve(process.env.GEMMA_OUT) : at("target/website");
export const source = () => process.env.GEMMA_DOCS || at("docs");
export const text = path => readFileSync(path, "utf8");
export const logo = () => text(at("website/site/icon.svg")).trim().replace("<svg", '<svg class="icon" aria-hidden="true"');
export const read = path => JSON.parse(text(path));
export const families = ["basics", "data", "math", "signals", "motion", "devices", "graphics", "scene", "sound"]
  .map(id => [id, read(at("libraries", id, "package.json"))]).map(([id, { description, gemma }]) => ({ id, description, ...gemma }));
export const homes = new Map(families.flatMap(({ id, nodes }) => Object.entries(nodes).map(([node, file]) => [node, { family: id, file: at("libraries", id, file) }])));
export const store = at("target/website-cards");
