import { constants, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { docs } from "./docs.js";
import { engine } from "./engine.js";
import { drawing } from "./faces.js";
import { page } from "./front.js";
import { headers } from "./headers.js";
import { at, families, homes, out, read, root, store, text } from "./kinds.js";
import { typed } from "./kit.js";
import { pack } from "./pack.js";

const within = folder => existsSync(folder) ? readdirSync(folder, { recursive: true, withFileTypes: true }).filter(entry => entry.isFile()).map(entry => join(entry.parentPath, entry.name).slice(folder.length + 1)) : [];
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
    if (old?.size === size && Math.abs(old.mtimeMs - mtimeMs) < 2) return false;
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(from, to, constants.COPYFILE_FICLONE);
    utimesSync(to, atime, mtime);
    return true;
  }
  if (!existsSync(to) || (typeof body === "string" ? text(to) !== body : !readFileSync(to).equals(body))) {
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, body);
    return true;
  }
  return false;
}

export async function prepare() {
  const files = new Map(), wrong = await engine(files);
  for (const [path, file] of files) put(path, file);
  return wrong;
}

export async function build({ tell = () => {}, whole = true, packed = false } = {}) {
  const files = new Map(), site = at("website/site"), save = path => { if (put(path, files.get(path))) tell(path); };
  let wrong = [], missing = 0;
  if (whole) {
    for (const path of within(site)) {
      if (path.endsWith(".ts")) files.set(path.slice(0, -3) + ".js", { text: typed(join(site, path)) });
      else if (path !== "index.html") files.set(path, { from: join(site, path) });
    }
    files.set("icon.svg", { from: join(site, "icon.svg") });
    files.set("_headers", { text: headers });
    wrong = await engine(files);
    missing = gallery(files);
    for (const path of files.keys()) save(path);
    const saved = new Set(files.keys());
    files.set("index.html", { text: await page(files) });
    for (const path of files.keys()) if (!saved.has(path)) save(path);
  }
  const laid = new Set(files.keys()), troubles = await docs(files, { made: save, strict: import.meta.main });
  for (const path of files.keys()) if (!laid.has(path)) save(path);
  if (whole) {
    const ids = new Set();
    new HTMLRewriter().on("[id]", { element(tag) { ids.add(tag.getAttribute("id")); } }).transform(files.get("docs/index.html").text);
    new HTMLRewriter().on("a[href]", { element(tag) {
      const href = tag.getAttribute("href"), url = new URL(href, "https://gemma.local/");
      if (url.origin === "https://gemma.local" && /^\/docs\/?$/.test(url.pathname) && url.hash && !ids.has(decodeURIComponent(url.hash.slice(1)))) wrong.push(`No target in the docs for ${href}`);
    } }).transform(files.get("index.html").text);
  }
  const pages = packed ? await pack(files) : [];
  if (packed) for (const path of files.keys()) save(path);
  if (whole) for (const path of within(out)) if (!files.has(path)) rmSync(join(out, path));
  if (missing) wrong.push(`${missing} nodes are not drawn yet: just website-cards`);
  if (!await drawing()) wrong.push("There is no graphics driver here, so the docs have no pictures");
  wrong.push(...troubles);
  return { wrong, files, pages };
}

function scanned(files, pages) {
  return [...pages, ...[...files.keys()].map(path => [path, readFileSync(join(out, path))])].map(([path, body]) => {
    const place = [root, homedir()].find(place => body.includes(place));
    return place && `${path} says where it was built: ${place}`;
  }).filter(Boolean);
}

if (import.meta.main) {
  const finished = process.argv[2] === "whole", { wrong, files, pages } = await build({ packed: finished });
  wrong.push(...scanned(files, pages));
  for (const trouble of wrong) console.log(trouble);
  process.exit(wrong.length ? 1 : 0);
}
