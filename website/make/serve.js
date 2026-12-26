import { watch } from "node:fs";
import { join } from "node:path";
import { name, version } from "../../release/version.js";
import { build } from "./build.js";
import { sent } from "./headers.js";
import { at, out, source } from "./kinds.js";

const latest = { version, name, files: {} };
const open = new Set();
const tell = message => { for (const page of open) try { page.enqueue(`data: ${JSON.stringify(message)}\n\n`); } catch { open.delete(page); } };

let building = build(), soon;
await building;
for (const folder of new Set([source(), at("website/site"), at("assets/icon.svg"), at("docs")])) try {
  watch(folder, { recursive: true }, (_, file) => {
    if (/(^|\/)\.|~$|\.swp$/.test(file ?? "")) return;
    clearTimeout(soon);
    soon = setTimeout(() => {
      building = building.then(build).then(() => tell({ file }), error => tell({ file, fault: String(error?.message ?? error) }));
    }, 90);
  });
} catch {}

const { url } = Bun.serve({
  hostname: "127.0.0.1",
  port: process.argv[2],
  idleTimeout: 0,
  async fetch(request) {
    const { pathname } = new URL(request.url), headers = { "Cache-Control": "no-cache", ...sent(pathname) };
    if (pathname === "/latest.json") return Response.json(latest, { headers });
    if (pathname === "/saved.js") return new Response(Bun.file(at("website/make/saved.js")), { headers });
    if (pathname === "/saved") {
      let own;
      return new Response(new ReadableStream({ start(page) { open.add(own = page); page.enqueue(": \n\n"); }, cancel() { open.delete(own); } }), { headers: { ...headers, "Content-Type": "text/event-stream" } });
    }
    const path = decodeURIComponent(pathname);
    if (path === "/docs") return Response.redirect("/docs/");
    let file = Bun.file(join(out, path.endsWith("/") ? path + "index.html" : path));
    if (!await file.exists()) file = Bun.file(join(out, path + ".html"));
    if (path.includes("..") || !await file.exists()) return new Response("There is nothing here.\n", { status: 404, headers });
    if (path.startsWith("/docs") && file.type.startsWith("text/html")) return new Response((await file.text()).replace("</head>", `<script type="module" src="/saved.js"></script></head>`), { headers: { ...headers, "Content-Type": file.type } });
    const [, first, last] = request.headers.get("Range")?.match(/^bytes=(\d+)-(\d*)$/) ?? [];
    Object.assign(headers, { "Accept-Ranges": "bytes", "Content-Type": file.type });
    if (first === undefined) return new Response(file, { headers });
    const end = Math.min(+(last || file.size - 1), file.size - 1);
    return new Response(file.slice(+first, end + 1), { status: 206, headers: { ...headers, "Content-Range": `bytes ${first}-${end}/${file.size}` } });
  },
});
console.log(String(url));
