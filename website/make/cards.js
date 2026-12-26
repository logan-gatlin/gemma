import { copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { at, homes, read, store, text } from "./kinds.js";

const [verb, ...given] = process.argv.slice(2);
const states = read(at("website/make/states.json")), known = `${store}/cards.json`, scanners = Object.fromEntries(["js", "ts"].map(loader => [loader, new Bun.Transpiler({ loader })]));
const needs = new Map(), toolkit = readdirSync(at("ui")).sort().map(file => text(at("ui", file))).join("");

function needed(path) {
  if (needs.has(path)) return needs.get(path);
  const found = scanners[path.slice(-2)].scanImports(text(path)).filter(({ path: to }) => /^\.|^@gemma\//.test(to)).map(({ path: to }) => Bun.resolveSync(to, dirname(path)));
  needs.set(path, found);
  return found;
}

function stamp(node) {
  const { family, file } = homes.get(node), files = new Set([file]);
  for (const path of files) for (const next of needed(path)) files.add(next);
  const hash = new Bun.CryptoHasher("sha256").update(toolkit);
  for (const path of [...files].sort()) hash.update(text(path));
  return hash.update(JSON.stringify([states[node] ?? null, read(at("libraries", family, "shots.json"))[node] ?? null])).digest("hex").slice(0, 16);
}

const verbs = {
  wanted() {
    const old = existsSync(known) ? read(known) : {};
    console.log((given.length ? given : [...homes.keys()].filter(node => old[node]?.stamp !== stamp(node))).join(" "));
  },
  shots([folder, ...nodes]) {
    const missing = nodes.filter(node => !existsSync(`${folder}/${node}${states[node] ? "." + states[node] : ""}.png`));
    const [chosen, plain] = [missing.filter(node => states[node]), missing.filter(node => !states[node])];
    if (plain.length) console.log(...plain, "--state", "default");
    if (chosen.length) console.log(...chosen, ...new Set(chosen.map(node => states[node])).values().flatMap(state => ["--state", state]));
  },
  keep([from]) {
    const sizes = read(`${from}/sizes.json`), old = existsSync(known) ? read(known) : {};
    mkdirSync(store, { recursive: true });
    for (const node in sizes) {
      for (const file of [`${node}.avif`, `${node}-large.avif`]) copyFileSync(`${from}/${file}`, `${store}/${file}`);
      const [w, h, W, H] = sizes[node];
      old[node] = { w, h, W, H, stamp: stamp(node) };
    }
    writeFileSync(known, JSON.stringify(old));
    copyFileSync(`${from}/told.json`, `${store}/told.json`);
  },
};
verbs[verb](given);
