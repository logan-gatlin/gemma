import { copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { at, families, homes, read, store, text } from "./kinds.js";

const [verb, ...given] = process.argv.slice(2);
const states = read(at("website/make/states.json")), known = `${store}/cards.json`, scanner = new Bun.Transpiler({ loader: "js" });
const needs = new Map(), toolkit = readdirSync(at("ui")).sort().map(file => text(at("ui", file))).join("");

function needed(path) {
  if (needs.has(path)) return needs.get(path);
  const found = scanner.scanImports(text(path)).filter(({ path: to }) => /^\.|^@gemma\//.test(to)).map(({ path: to }) => Bun.resolveSync(to, dirname(path)));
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

const seenIn = (part, side) => part && typeof part === "object" ? Object.entries(part).flatMap(([key, value]) =>
  key === side && typeof value === "string" ? [value.replace(/\d+$/, "")] : seenIn(value, side)) : [];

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
  facts([kinds, sizes]) {
    const { nodes } = read(kinds), facts = Object.entries(read(sizes)).map(([node, [w, h, W, H]]) => {
      const { metadata, display, interface: { labels, words } } = nodes[`@gemma/${homes.get(node).family}#${node}`];
      const ports = side => {
        const order = seenIn(display, side.slice(0, -1)), place = port => (order.indexOf(port) + 1000) % 1000;
        return Object.entries(words?.[side] ?? {}).sort(([a], [b]) => place(a) - place(b)).map(([port, says]) => [labels[side][port], says]);
      };
      return [node, { name: metadata.name, does: metadata.description, w, h, W, H, takes: ports("inputs"), gives: ports("outputs"), stamp: stamp(node) }];
    });
    console.log(JSON.stringify(Object.fromEntries(facts)));
  },
  keep([from]) {
    const fresh = read(`${from}/facts.json`), old = existsSync(known) ? read(known) : {};
    mkdirSync(store, { recursive: true });
    for (const node in fresh) for (const file of [`${node}.avif`, `${node}-large.avif`]) copyFileSync(`${from}/${file}`, `${store}/${file}`);
    const all = { ...old, ...fresh }, order = families.flatMap(({ nodes }) => Object.keys(nodes)).filter(node => all[node]);
    writeFileSync(known, JSON.stringify(Object.fromEntries(order.map(node => [node, all[node]]))));
  },
};
verbs[verb](given);
