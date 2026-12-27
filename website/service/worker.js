import installer from "./install.sh";
import { page } from "./pages.js";

const system = "linux-x86_64", soon = "public, max-age=60", forever = "public, max-age=31536000, immutable";
const missing = () => new Response("There is nothing here.\n", { status: 404 });

async function send(request, bucket, key, life) {
  const { headers, method } = request, wanted = { range: headers, onlyIf: headers };
  const found = method === "HEAD" ? await bucket.head(key) : await bucket.get(key, wanted);
  if (!found) return missing();
  const answer = new Headers({ "Accept-Ranges": "bytes", "Cache-Control": life, "Content-Encoding": "identity", ETag: found.httpEtag });
  answer.set("Content-Type", key.endsWith(".json") ? "application/json" : "application/x-xz");
  if (method === "HEAD") {
    answer.set("Content-Length", found.size);
    return new Response(null, { headers: answer });
  }
  if (!found.body) return new Response(null, { status: 304, headers: answer });
  if (!headers.has("Range")) {
    answer.set("Content-Length", found.size);
    return new Response(found.body, { headers: answer });
  }
  const { offset = found.size - found.range.suffix, length = found.size - offset } = found.range;
  answer.set("Content-Range", `bytes ${offset}-${offset + length - 1}/${found.size}`);
  answer.set("Content-Length", length);
  return new Response(found.body, { status: 206, headers: answer });
}

async function newest(bucket) {
  const found = await bucket.get("latest.json");
  return found && await found.json();
}

async function film(request, site) {
  const answer = await site.fetch(request), headers = new Headers(answer.headers);
  if (answer.status !== 200) return answer;
  headers.set("Accept-Ranges", "bytes");
  const [, first, last] = request.headers.get("Range")?.match(/^bytes=(\d*)-(\d*)$/) ?? [];
  const same = [null, headers.get("ETag")].includes(request.headers.get("If-Range"));
  if (request.method === "HEAD" || !same || !first && !last) return new Response(answer.body, { headers });
  const body = await answer.arrayBuffer(), size = body.byteLength;
  const from = first ? +first : Math.max(0, size - last), to = first && last ? Math.min(+last, size - 1) : size - 1;
  headers.set("Content-Range", from > to ? `bytes */${size}` : `bytes ${from}-${to}/${size}`);
  headers.delete("Content-Length");
  return from > to ? new Response(null, { status: 416, headers }) : new Response(body.slice(from, to + 1), { status: 206, headers });
}

export default {
  async fetch(request, { SITE, RELEASES }, later) {
    if (!["GET", "HEAD"].includes(request.method)) return new Response(null, { status: 405, headers: { Allow: "GET, HEAD" } });
    const { origin, host, pathname, search } = new URL(request.url);
    if (request.headers.get("X-Forwarded-Proto") === "http") return new Response(null, { status: 308, headers: { Location: `https://${host}${pathname}${search}`, "Cache-Control": soon } });
    const found = page(request, pathname, later);
    if (found) return found;
    if (pathname === "/latest.json") return send(request, RELEASES, "latest.json", soon);
    if (pathname.startsWith("/releases/")) return send(request, RELEASES, pathname.slice(1), forever);
    if (/\.(mp4|webm)$/.test(pathname)) return film(request, SITE);
    if (pathname !== "/download" && pathname !== "/install.sh") return SITE.fetch(request);
    const latest = await newest(RELEASES);
    if (!latest) return missing();
    const { file, sha256, size } = latest.files[system];
    if (pathname === "/download") return new Response(null, { status: 302, headers: { Location: file, "Cache-Control": soon } });
    const known = { url: origin + file, sha256, name: latest.name, size: Math.round(size / 1e6) };
    const script = installer.replace(/@(\w+)@/g, (_, word) => known[word]);
    return new Response(script, { headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": soon } });
  },
};
