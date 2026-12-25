import { constants, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { docs } from "./docs.js";
import { engine } from "./engine.js";
import { drawing } from "./faces.js";
import { at, families, homes, out, read, store, text } from "./kinds.js";

const within = folder => existsSync(folder) ? readdirSync(folder, { recursive: true, withFileTypes: true }).filter(entry => entry.isFile()).map(entry => join(entry.parentPath, entry.name).slice(folder.length + 1)) : [];
const count = project => read(at("website/make/projects", project, "workspace.json")).graph.nodes.length;

const paint = source => source.trim().replace(/&/g, "&amp;").replace(/</g, "&lt;")
  .replace(/("(?:[^"\n]*)"|`[^`]*`)|\b(import|from|export|default|const|return|null)\b|\b(\d[\d.]*)\b/g, (all, string, word) => `<span class="${string ? "s" : word ? "k" : "n"}">${all}</span>`);

function page() {
  const fills = { cards: homes.size, fall: count("fall"), code: paint(text(homes.get("oscillator").file)) };
  return text(at("website/site/index.html")).replace(/(<(?:span|code) data-fill="(\w+)">)/g, (open, _, key) => open + fills[key]);
}

function shelves(files) {
  const drawn = existsSync(`${store}/cards.json`) ? read(`${store}/cards.json`) : {}, cards = {};
  const show = (from, name) => ["webp", "webm"].map(kind => {
    const there = existsSync(`${from}.${kind}`);
    if (there) files.set(`does/${name}.${kind}`, { from: `${from}.${kind}` });
    return there;
  });
  const listed = families.map(({ id, displayName: name, description: does, nodes, groups = {} }) => {
    const shelf = Object.keys(nodes).filter(node => drawn[node]);
    const kept = Object.entries(groups).map(([word, ids]) => [word, ids.filter(node => shelf.includes(node))]).filter(([, ids]) => ids.length);
    const rest = shelf.filter(node => !kept.some(([, ids]) => ids.includes(node)));
    if (rest.length) kept.push([kept.length ? "More" : "", rest]);
    for (const node of shelf) {
      const { stamp, takes, gives, ...facts } = drawn[node], variants = at("libraries", id, "variants", node);
      const [seen, film] = show(at("libraries", id, "demos", node), node);
      const titles = existsSync(variants) ? readdirSync(variants).sort() : [];
      const ready = titles.map(title => {
        const slug = `${node}-${title.toLowerCase().replace(/ /g, "-")}`, [seen, film] = show(join(variants, title, "demo"), slug);
        return seen && [title, slug, film];
      }).filter(Boolean);
      cards[node] = { ...facts, seen, film, takes, gives, ready };
      for (const file of [`${node}.avif`, `${node}-large.avif`]) files.set(`cards/${file}`, { from: `${store}/${file}` });
    }
    return { id, name, does, groups: kept };
  });
  files.set("cards/cards.json", { text: JSON.stringify({ families: listed, cards }) });
  return homes.size - Object.keys(cards).length;
}

function put(path, { from, text: body }) {
  const to = join(out, path);
  if (from) {
    const { size, mtimeMs, atime, mtime } = statSync(from), old = statSync(to, { throwIfNoEntry: false });
    if (old?.size === size && Math.abs(old.mtimeMs - mtimeMs) < 2) return;
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(from, to, constants.COPYFILE_FICLONE);
    utimesSync(to, atime, mtime);
  } else if (!existsSync(to) || (typeof body === "string" ? text(to) !== body : !readFileSync(to).equals(body))) {
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, body);
  }
}

export async function build() {
  const files = new Map(), site = at("website/site");
  for (const path of within(site)) files.set(path, { from: join(site, path) });
  files.set("index.html", { text: page() });
  files.set("minerals.json", { from: at("src/release/minerals.json") });
  const wrong = engine(files), missing = shelves(files);
  for (const [path, file] of files) put(path, file);
  const laid = new Set(files.keys()), troubles = await docs(files);
  for (const [path, file] of files) if (!laid.has(path)) put(path, file);
  for (const path of within(out)) if (!files.has(path)) rmSync(join(out, path));
  if (missing) wrong.push(`${missing} cards are not drawn yet: just website-cards`);
  if (!await drawing()) wrong.push("There is no graphics driver here, so the docs have no pictures");
  wrong.push(...troubles);
  for (const trouble of wrong) console.log(trouble);
  return wrong;
}

if (import.meta.main) {
  const wrong = await build();
  process.exit(process.argv[2] === "whole" && wrong.length ? 1 : 0);
}
