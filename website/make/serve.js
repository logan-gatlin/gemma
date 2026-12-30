import { existsSync, watch } from "node:fs";
import { join } from "node:path";
import { name, version } from "../../release/version.js";
import { typed } from "./kit.js";
import { page } from "./front.js";
import { sent } from "./headers.js";
import { at, out, source, text } from "./kinds.js";

const site = at("website/site"), latest = { version, name, files: {} }, boot = Date.now().toString(36);
const open = new Set(), line = message => `retry: 300\ndata: ${JSON.stringify(message)}\n\n`;
let turn = 0, front;
const say = body => { for (const one of open) try { one.enqueue(body); } catch { open.delete(one); } };
const tell = message => say(line({ ...message, turn: `${boot}-${++turn}` }));

let maker, settled, busy = 0, up = Promise.withResolvers();
function make(whole) {
  busy++;
  maker.send({ whole });
}
function start() {
  maker?.kill();
  busy = 0;
  maker = Bun.spawn([process.execPath, at("website/make/maker.js")], {
    stdio: ["ignore", "inherit", "inherit"],
    ipc({ path, wrong, fault }, from) {
      if (from !== maker) return;
      if (path) {
        if (settled === undefined) return;
        if (/^docs\/[^/]+\.html$/.test(path)) tell({ html: "/" + path.replace(/(index)?\.html$/, "") });
        else if (/^(nodes\.json|engine\/|docs\/(art|assets|prints)\/)/.test(path)) tell({ file: "/" + path });
        return;
      }
      busy--;
      if (fault) { console.error(fault); tell({ fault: fault.split("\n")[0] }); }
      else {
        const said = wrong.join("\n");
        if (said !== settled) console.log(said || "Everything is in order");
        settled = said;
        tell({ calm: true });
      }
      up.resolve();
    },
  });
  make(true);
}
start();
process.on("exit", () => maker.kill());

const changed = new Set();
let soon;
async function settle() {
  const files = [...changed].filter(file => existsSync(at(file)));
  changed.clear();
  const sheets = files.filter(file => /^website\/site\/.*\.css$/.test(file)), own = files.filter(file => file.startsWith("website/site/") && !sheets.includes(file));
  if (files.some(file => file === "website/site/index.html" || file.startsWith("website/make/projects/"))) try { front = page(); await front; tell({ html: "/" }); } catch (error) { front = undefined; tell({ fault: String(error) }); }
  for (const file of sheets) try {
    const body = text(at(file));
    if (body.trim()) tell({ css: file.slice(12), body });
  } catch {}
  for (const file of own) if (!/index\.html$/.test(file)) tell({ file: file.slice(12).replace(/\.ts$/, ".js") });
  if (files.includes("website/make/saved.js")) tell({ again: true });
  if (files.some(file => /^website\/make\/(?!saved\.js|serve\.js).*\.js$|^website\/site\/docs\/.*\.ts$|^docs\/[^/]+\.js$|^libraries\/[^/]+\/package\.json$|^release\//.test(file))) start();
  else if (files.some(file => /^(libraries|website\/make\/projects|website\/site\/.*fonts)\//.test(file))) make(true);
  else if (files.some(file => file.startsWith("docs/"))) make(false);
}
const eye = (folder, named) => watch(folder, { recursive: true }, (_, file) => {
  if (!/\.\w+$/.test(file ?? "") || /(^|\/)(\.|node_modules)|~$|\.(swp|tmp)|\.tmp\./.test(file)) return;
  changed.add(`${named}/${file}`);
  clearTimeout(soon);
  soon = setTimeout(settle, 5);
});
for (const folder of ["website/site", "website/make", "docs", "libraries"]) eye(at(folder), folder);
if (source() !== at("docs")) eye(source(), "docs");
setInterval(() => say(": \n\n"), 15000);

const script = () => `<meta name="turn" content="${boot}-${turn}"><script type="module" src="/saved.js"></script></head>`;
const found = async path => {
  if (path.includes("..")) return null;
  for (const name of [path.endsWith("/") ? path + "index.html" : path, path + ".html"]) for (const place of [site, out]) {
    const file = Bun.file(join(place, name));
    if (await file.exists()) return file;
  }
  return null;
};

const { url } = Bun.serve({
  hostname: process.env.GEMMA_HOST ?? "127.0.0.1",
  port: process.argv[2],
  idleTimeout: 0,
  async fetch(request) {
    const { pathname } = new URL(request.url), headers = { "Cache-Control": "no-cache", ...sent(pathname) };
    if (pathname === "/latest.json") return Response.json(latest, { headers });
    if (pathname === "/saved.js") return new Response(Bun.file(at("website/make/saved.js")), { headers });
    if (pathname === "/saved") {
      let own;
      return new Response(new ReadableStream({
        start(page) { open.add(own = page); page.enqueue(line({ hello: true, turn: `${boot}-${turn}` })); },
        cancel() { open.delete(own); },
      }), { headers: { ...headers, "Content-Type": "text/event-stream", "X-Accel-Buffering": "no" } });
    }
    const path = decodeURIComponent(pathname);
    if (path === "/docs") return Response.redirect("/docs/");
    const html = body => new Response(body.replace("</head>", script), { headers: { ...headers, "Content-Type": "text/html;charset=utf-8" } });
    if (path === "/" || path === "/index.html") return html(await (front ??= page()));
    if (settled === undefined && busy) await up.promise;
    if (path.endsWith(".js") && !path.includes("..")) {
      const script = join(site, path.slice(0, -3) + ".ts");
      if (existsSync(script)) return new Response(typed(script), { headers: { ...headers, "Content-Type": "text/javascript;charset=utf-8" } });
    }
    const file = await found(path);
    if (!file) return new Response("There is nothing here.\n", { status: 404, headers });
    if (file.type.startsWith("text/html")) return html(await file.text());
    const tag = `"${file.lastModified.toString(36)}-${file.size.toString(36)}"`;
    Object.assign(headers, { "Accept-Ranges": "bytes", "Content-Type": file.type, ETag: tag });
    if (/\.woff2$/.test(path)) headers["Cache-Control"] = "private, max-age=86400";
    if (path.endsWith(".json")) delete headers["X-Content-Type-Options"];
    if (request.headers.get("If-None-Match")?.replaceAll("W/", "") === tag) return new Response(null, { status: 304, headers });
    const [, first, last] = request.headers.get("Range")?.match(/^bytes=(\d+)-(\d*)$/) ?? [];
    if (first === undefined) return new Response(file, { headers });
    const end = Math.min(+(last || file.size - 1), file.size - 1);
    return new Response(file.slice(+first, end + 1), { status: 206, headers: { ...headers, "Content-Range": `bytes ${first}-${end}/${file.size}` } });
  },
});
console.log(String(url));
