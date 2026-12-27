import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { constants, createBrotliCompress } from "node:zlib";
import { sent } from "./headers.js";
import { at, out, text } from "./kinds.js";

const site = path => at("website/site", path), print = (body, length = 12) => createHash("sha256").update(body).digest("base64url").slice(0, length);
const small = css => css.replace(/@font-face\s*\{[^}]*\}\s*/g, "").replace(/\s*\n\s*/g, "").replace(/\s*([{};,])\s*/g, "$1").replace(/;\}/g, "}").replace(/:\s+/g, ":");
const inline = code => code.replaceAll("</script", "<\\/script").replaceAll("<!--", "<\\!--");
const signs = { quot: '"', amp: "&", lt: "<", gt: ">", nbsp: "\u00a0" }, plain = body => body.replace(/&(\w+);/g, (all, name) => signs[name] ?? all);
const ALL = Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i)).join("") + " ff fi fl ffi ffl ";
const drawn = svg => `data:image/svg+xml,${svg.trim().replace(/\s+/g, " ").replaceAll('"', "'").replaceAll("#", "%23").replaceAll("<", "%3C").replaceAll(">", "%3E")}`, ICON = `<link rel="icon" href="${drawn(text(site("icon.svg")))}">`;

async function bundled(path, ...external) {
  const { success, logs, outputs } = await Bun.build({ entrypoints: [site(path)], minify: true, target: "browser", external });
  if (!success) throw new AggregateError(logs, `${path} can't be bundled`);
  return (await outputs[0].text()).trim();
}

function told(html, ...places) {
  let all = " ";
  const reader = new HTMLRewriter();
  for (const place of places) reader.on(place, { text({ text }) { all += text; } });
  reader.transform(html);
  return plain(all);
}

const FONTS = {
  Besley: () => "fonts/besley.woff2",
  "Noto Sans": weight => ({ 400: "docs/fonts/noto-regular.woff2", 500: "docs/fonts/noto-medium.woff2", 700: "fonts/noto-bold.woff2" })[weight],
  "Cascadia Mono": () => "fonts/cascadia.woff2",
  "Adwaita Sans": () => "docs/fonts/adwaita.woff2",
};
function lettered(named, wanted) {
  const store = at("target/website-fonts"), script = at("website/make/fonts.py"), tool = text(script);
  const jobs = wanted.map(([family, weight, words]) => {
    const font = site(FONTS[family](weight)), range = String(weight).split(" ").map(Number);
    const job = { text: [...new Set(words)].sort().join("") + " " + [...new Set(words.match(/ff[il]?|f[il]/g))].sort().join(" "), weight: range[1] ? range : range[0], more: family === "Adwaita Sans" ? ["tnum"] : [] };
    return { family, weight, job: { font, ...job }, file: join(store, print(readFileSync(font).toString("base64") + JSON.stringify(job) + tool, 24)) };
  });
  const absent = jobs.filter(({ file }) => !existsSync(file));
  if (absent.length) {
    const made = Bun.spawnSync(["python3", script], { stdin: Buffer.from(JSON.stringify(absent.map(({ job }) => job))) });
    if (!made.success) throw new Error(`The fonts can't be cut:\n${made.stderr}`);
    mkdirSync(store, { recursive: true });
    for (const [i, body] of JSON.parse(made.stdout).entries()) writeFileSync(absent[i].file, body);
  }
  return `<script>for(const[name,weight,body]of${JSON.stringify(jobs.map(({ family, weight, file }) => [named(family), String(weight), text(file)]))})document.fonts.add(new FontFace(name,Uint8Array.from(atob(body),sign=>sign.charCodeAt()),{weight}))</script>`;
}

const BREAK = "<!--break-->";
const REST = `${BREAK}<script>if(!document.hidden&&!location.hash&&performance.getEntriesByType("navigation")[0]?.type==="navigate"&&!performance.getEntriesByType("paint").length){let left=5;const url=URL.createObjectURL(new Blob(["pause()"],{type:"text/javascript"}));requestAnimationFrame(()=>{left=0});(globalThis.pause=()=>{if(left-->0)document.write('<script src="'+url+'"><\\/script>')})()}</script>`;
const ahead = to => `<template id="next"><script type="speculationrules">${JSON.stringify({ prefetch: [{ urls: [to], eagerness: "immediate" }], prerender: [{ where: { href_matches: { pathname: to } }, eagerness: "eager" }] })}</script></template><script>addEventListener("load",()=>setTimeout(()=>fetch("${to}",{priority:"low"}).then(answer=>answer.blob()).catch(()=>{}).then(()=>{if(HTMLScriptElement.supports?.("speculationrules"))document.head.append(document.querySelector("#next").content)}),300))</script>`;
const strange = (...bodies) => [...new Set(bodies.join(""))].filter(sign => sign > "~").join("");
const styled = (files, ...paths) => paths.map(path => small(text(site(path))).replace(/url\("(art\/\w+\.svg)"\)/g, (_, file) => `url("${drawn(files.get("docs/" + file).text ?? text(site("docs/" + file)))}")`)).join("");
const versioned = (code, versions) => Object.entries(versions).reduce((code, [name, version]) => code.replaceAll(name, `${name}?v=${version}`), code);
const swap = (html, ...pairs) => pairs.reduce((html, [from, to]) => {
  if (!html.includes(from)) throw new Error(`The page has no ${from}`);
  return html.replace(from, () => to);
}, html);

const printed = (html, files, from = "") => html.replace(/ src="((?:docs\/)?prints\/[^"]+\.png)"/g, (all, path) => {
  const body = files.get(from + path)?.text;
  return body?.length < 4096 ? ` src="data:image/png;base64,${Buffer.from(body).toString("base64")}"` : all;
});

async function docs(files) {
  const html = files.get("docs/index.html").text, search = files.get("docs/search.json").text, painter = await bundled("docs/painter.js"), [fold, reader] = await Promise.all(["docs/fold.js", "docs/reader.js"].map(bundled));
  const whole = ALL + strange(plain(html), search);
  const first = lettered(family => family.replace(" ", "") + 0, [
    ["Besley", 400, told(html, ".intro .lead")], ["Besley", 800, told(html, ".docs", ".group", ".spine > span", "h1")],
    ["Noto Sans", 400, "Search" + told(html, ".intro .note", ".show p")], ["Noto Sans", 500, "/" + told(html, ".all b")], ["Noto Sans", 700, told(html, ".list")],
    ["Cascadia Mono", 400, "0123456789" + told(html, ".intro code")],
  ]) + lettered(family => family, [["Noto Sans", 700, told(html, ".intro .shown")], ["Adwaita Sans", 400, told(html, ".intro .shown")]]);
  const rest = lettered(family => family, [
    ["Besley", "400 900", told(html, "h2", "h3", "h4", ".lead", ".prose")], ["Noto Sans", 400, whole], ["Noto Sans", 500, whole], ["Noto Sans", 700, whole], ["Cascadia Mono", "400 700", whole], ["Adwaita Sans", 400, told(html, ".shown")],
  ]);
  const own = `.side,.intro{--sans:NotoSans0,"Noto Sans",sans-serif;--mono:CascadiaMono0,"Cascadia Mono",monospace;--slab:Besley0,Besley,Georgia,serif;font-family:var(--sans)}.veil b{font-family:"Noto Sans",sans-serif}`;
  const code = versioned(reader, { "painter.js": print(painter), "search.json": print(search) });
  const page = swap(html.replace(/<link rel="preload"[^>]*>\s*/g, ""),
    ['<link rel="icon" href="../icon.svg">', ICON],
    ['<link rel="stylesheet" href="docs.css"><link rel="stylesheet" href="card.css"><link rel="stylesheet" href="plate.css">', `<style>${styled(files, "docs/docs.css", "docs/card.css", "docs/plate.css")}${own}</style>${first}`],
    ['<script src="fold.js"></script>', `<script>${inline(fold)}</script>`],
    ['<script type="module" src="reader.js"></script>', ""],
    ['<svg class="hidden"', `${REST}${rest}<svg class="hidden"`],
    ["</body>", `<script type="module">${inline(code)}</script>${ahead("/")}</body>`],
  );
  return { "/docs/": printed(page, files, "docs/").split(BREAK), "/docs/painter.js": [painter], "/docs/search.json": [search] };
}

async function front(files) {
  const html = files.get("index.html").text, nodes = files.get("nodes.json").text, fall = readFileSync(site("art/fall.bin")), title = readFileSync(site("art/title.avif"));
  const [player, world, hand, scenes, page] = await Promise.all([bundled("player.js"), bundled("docs/world.js"), bundled("hand.js"), bundled("scenes.js"), bundled("page.js", "*/docs/world.js")]);
  const first = lettered(family => family.replace(" ", "") + 0, [
    ["Besley", 400, told(html, ".free p")], ["Besley", 750, told(html, "h1")], ["Besley", 800, told(html, ".free h2")], ["Noto Sans", 700, told(html, ".bar")],
  ]);
  const more = ALL + strange(plain(html), nodes);
  const rest = lettered(family => family, [["Besley", "400 800", ALL], ["Noto Sans", 700, more], ["Adwaita Sans", 400, "0123456789.,+−°%×…" + told(html, ".node")], ["Cascadia Mono", 400, "gemma.logan.md" + told(html, ".install code")]]), last = lettered(family => family, [["Noto Sans", 400, more], ["Noto Sans", 500, more]]);
  const own = `.title,.free{font-family:Besley0,Besley,Georgia,serif}.bar{font-family:NotoSans0,"Noto Sans",sans-serif}`;
  const made = swap(html.replace(/<link rel="preload"[^>]*>\s*/g, "").replace(/<link rel="stylesheet"[^>]*>\s*/g, ""),
    ['<link rel="icon" href="icon.svg">', `${ICON}<style>${styled(files, "style.css")}${own}</style>${first}`],
    ['<script src="hand.js"></script>', `<script>${inline(hand)}</script>`],
    ['src="art/title.avif"', `src="data:image/avif;base64,${title.toString("base64")}"`],
    ['<script type="module" async src="scenes.js"></script>', ""],
    ['<div class="hidden" data-fill="defs"', `<script type="module" async>${inline(versioned(scenes, { "player.js": print(player), "art/fall.bin": print(fall) }))}</script>${REST}<style>${styled(files, "docs/card.css", "docs/plate.css", "docs/floor.css", "library.css", "style.css")}</style>${rest}<div class="hidden" data-fill="defs"`],
    ['<script type="module" src="page.js"></script>', `${last}<script type="module">${inline(versioned(page, { "docs/world.js": print(world), "nodes.json": print(nodes) }))}</script>${ahead("/docs/")}`],
  );
  return { "/": printed(made, files).split(BREAK), "/player.js": [player], "/art/fall.bin": [fall], "/docs/world.js": [world], "/nodes.json": [nodes] };
}

const TYPES = { html: "text/html; charset=utf-8", js: "text/javascript; charset=utf-8", json: "application/json", bin: "application/octet-stream" };
function tight(parts) {
  const { promise, resolve, reject } = Promise.withResolvers(), made = [], cuts = [], size = () => made.reduce((sum, { length }) => sum + length, 0);
  const press = createBrotliCompress({ params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_LGWIN]: 22, [constants.BROTLI_PARAM_SIZE_HINT]: parts.reduce((sum, part) => sum + Buffer.byteLength(part), 0) } });
  press.on("data", part => made.push(part)).on("error", reject).on("end", () => resolve({ body: Buffer.concat(made), cuts }));
  const step = ([part, ...rest]) => {
    if (!rest.length) return press.end(part);
    press.write(part);
    press.flush(constants.BROTLI_OPERATION_FLUSH, () => setImmediate(() => { cuts.push(size()); step(rest); }));
  };
  step(parts);
  return promise;
}
const KEPT = ["fonts/noto-bold.woff2", "docs/fonts/adwaita.woff2", "fonts/cascadia.woff2", "art/fall.avif", "art/share.jpg"], SPENT = /^(docs\/)?(\w+\.(js|css|json|html|svg)|engine\/\w+\.js|fonts\/[\w-]+\.woff2|art\/\w+\.(json|bin|svg)|art\/title\.avif)$/;
export async function pack(files) {
  const made = { ...await front(files), ...await docs(files) }, room = out + "-pages", names = [], told = [];
  rmSync(room, { recursive: true, force: true });
  mkdirSync(room, { recursive: true });
  for (const [path, parts] of Object.entries(made)) {
    const { body, cuts } = await tight(parts), whole = parts.length > 1 ? parts.join("") : parts[0], page = path.endsWith("/"), name = `${print(whole)}.br`, life = page ? "public, max-age=600, stale-while-revalidate=604800" : "public, max-age=31536000, immutable";
    writeFileSync(join(room, name), body);
    names.push(name);
    told.push([path, cuts, { "Content-Type": TYPES[page ? "html" : path.split(".").at(-1)], "Content-Encoding": "br", "Cache-Control": life + ", no-transform", ETag: `"${print(whole)}"`, ...sent(path, page ? whole : "") }]);
  }
  writeFileSync(join(room, "pages.js"), names.map((name, i) => `import body${i} from "./${name}";\n`).join("") + `export default {\n${told.map(([path, cuts, headers], i) => `  ${JSON.stringify(path)}: { body: body${i}, cuts: ${JSON.stringify(cuts)}, headers: ${JSON.stringify(headers)} },\n`).join("")}};\n`);
  for (const path of files.keys()) if (SPENT.test(path) && !KEPT.includes(path)) files.delete(path);
  files.set("docs/engine/worker.js", { text: await bundled("docs/engine/worker.js") });
  return Object.entries(made).map(([path, parts]) => [path, parts.join("")]);
}
