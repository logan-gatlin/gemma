import { constants, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { name, version } from "../../release/version.js";
import { docs } from "./docs.js";
import { engine } from "./engine.js";
import { drawing } from "./faces.js";
import { headers } from "./headers.js";
import { at, families, homes, out, read, root, store, text } from "./kinds.js";

const within = folder => existsSync(folder) ? readdirSync(folder, { recursive: true, withFileTypes: true }).filter(entry => entry.isFile()).map(entry => join(entry.parentPath, entry.name).slice(folder.length + 1)) : [];
const count = project => Object.keys(read(at("website/make/projects", project, "workspace.json")).nodes).length;

const paint = source => source.replace(/&/g, "&amp;").replace(/</g, "&lt;")
  .replace(/("(?:[^"\n]*)"|`[^`]*`)|\b(import|from|export|default|const|if|return|null)\b|\b(\d[\d.]*)\b/g, (all, string, word) => `<span class="${string ? "s" : word ? "k" : "n"}">${all}</span>`);

const written = line => `<span class="line" style="--in:${line.match(/^ */)[0].length + 2}ch">${paint(line)}</span>`;

function page() {
  const lines = text(homes.get("oscillator").file).trim().split("\n");
  const fills = { nodes: homes.size, fall: count("fall"), code: lines.map(written).join(""), lines: lines.length, latest: `${version}, ${name}` };
  return text(at("website/site/index.html")).replace(/(<(?:span|code) data-fill="(\w+)">)/g, (open, _, key) => open + fills[key]);
}

function gallery(files) {
  const [drawn, told] = ["cards", "told"].map(name => existsSync(`${store}/${name}.json`) ? read(`${store}/${name}.json`) : {}), nodes = {};
  const show = (from, name) => ["webp", "webm"].map(kind => {
    const there = existsSync(`${from}.${kind}`);
    if (there) files.set(`does/${name}.${kind}`, { from: `${from}.${kind}` });
    return there;
  });
  const listed = families.map(({ id, name, description: about, nodes: all, groups = {} }) => {
    const there = Object.keys(all).filter(node => drawn[node] && told[node]);
    const kept = Object.entries(groups).map(([word, ids]) => [word, ids.filter(node => there.includes(node))]).filter(([, ids]) => ids.length);
    const rest = there.filter(node => !kept.some(([, ids]) => ids.includes(node)));
    if (rest.length) kept.push([kept.length ? "More" : "", rest]);
    for (const node of there) {
      const { w, h, W, H } = drawn[node], variants = at("libraries", id, "variants", node);
      const [, film] = show(at("libraries", id, "demos", node), node);
      const titles = existsSync(variants) ? readdirSync(variants).sort() : [];
      const ready = titles.map(name => {
        const slug = name.toLowerCase().replace(/ /g, "-"), [seen, film] = show(join(variants, name, "demo"), `${node}-${slug}`);
        const { description: about = "", tags = [] } = read(join(variants, name, "setup.json"));
        return seen && { slug, name, about: about.replace(/([^.!?])$/, "$1."), tags, film };
      }).filter(Boolean);
      nodes[node] = { ...told[node], w, h, W, H, film, ready };
      for (const file of [`${node}.avif`, `${node}-large.avif`]) files.set(`cards/${file}`, { from: `${store}/${file}` });
    }
    return { id, name, about, groups: kept };
  });
  files.set("nodes.json", { text: JSON.stringify({ families: listed, nodes }) });
  return homes.size - Object.keys(nodes).length;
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
  files.set("icon.svg", { from: at("assets/icon.svg") });
  files.set("index.html", { text: page() });
  files.set("_headers", { text: headers });
  const wrong = engine(files), missing = gallery(files);
  for (const [path, file] of files) put(path, file);
  const laid = new Set(files.keys()), troubles = await docs(files);
  for (const [path, file] of files) if (!laid.has(path)) put(path, file);
  for (const path of within(out)) if (!files.has(path)) rmSync(join(out, path));
  if (missing) wrong.push(`${missing} nodes are not drawn yet: just website-cards`);
  if (!await drawing()) wrong.push("There is no graphics driver here, so the docs have no pictures");
  for (const path of files.keys()) {
    const body = readFileSync(join(out, path)), place = [root, homedir()].find(place => body.includes(place));
    if (place) wrong.push(`${path} says where it was built: ${place}`);
  }
  wrong.push(...troubles);
  for (const trouble of wrong) console.log(trouble);
  return wrong;
}

if (import.meta.main) {
  const wrong = await build();
  process.exit(process.argv[2] === "whole" && wrong.length ? 1 : 0);
}
