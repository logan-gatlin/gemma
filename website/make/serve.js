import { join } from "node:path";
import { build, out } from "./build.js";

const latest = { version: "0.0.1", name: "Barium", files: {} };
build();

const { url } = Bun.serve({
  hostname: "127.0.0.1",
  port: process.argv[2],
  async fetch(request) {
    const { pathname } = new URL(request.url), headers = { "Cache-Control": "no-cache" };
    if (pathname === "/latest.json") return Response.json(latest, { headers });
    const path = decodeURIComponent(pathname), file = Bun.file(join(out, path.endsWith("/") ? path + "index.html" : path));
    if (path.includes("..") || !await file.exists()) return new Response("There is nothing here.\n", { status: 404, headers });
    const [, first, last] = request.headers.get("Range")?.match(/^bytes=(\d+)-(\d*)$/) ?? [];
    Object.assign(headers, { "Accept-Ranges": "bytes", "Content-Type": file.type });
    if (first === undefined) return new Response(file, { headers });
    const end = Math.min(+(last || file.size - 1), file.size - 1);
    return new Response(file.slice(+first, end + 1), { status: 206, headers: { ...headers, "Content-Range": `bytes ${first}-${end}/${file.size}` } });
  },
});
console.log(String(url));
