import installer from "./install.sh";
import { page, type Context } from "./pages.js";

interface Release { name: string; files: Record<string, { file: string; sha256: string; size: number }> }
interface Stored {
  httpEtag: string; size: number; range: { offset: number; length?: number } | { suffix: number };
  body?: ReadableStream<Uint8Array>; json(): Promise<Release>;
}
interface Bucket {
  head(key: string): Promise<Pick<Stored, "httpEtag" | "size"> & { body?: never } | null>;
  get(key: string, options?: { range: Headers; onlyIf: Headers }): Promise<Stored | null>;
}
interface Bindings { SITE: { fetch(request: Request): Promise<Response> }; RELEASES: Bucket }

const system = "linux-x86_64", soon = "public, max-age=60", forever = "public, max-age=31536000, immutable";
const missing = () => new Response("There is nothing here.\n", { status: 404 });

async function send(request: Request, bucket: Bucket, key: string, life: string) {
  const { headers, method } = request, wanted = { range: headers, onlyIf: headers };
  const found = method === "HEAD" ? await bucket.head(key) : await bucket.get(key, wanted);
  if (!found) return missing();
  const answer = new Headers({ "Accept-Ranges": "bytes", "Cache-Control": life, "Content-Encoding": "identity", ETag: found.httpEtag });
  answer.set("Content-Type", key.endsWith(".json") ? "application/json" : "application/x-xz");
  if (method === "HEAD") {
    answer.set("Content-Length", String(found.size));
    return new Response(null, { headers: answer });
  }
  if (!found.body) return new Response(null, { status: 304, headers: answer });
  if (!headers.has("Range")) {
    answer.set("Content-Length", String(found.size));
    return new Response(found.body, { headers: answer });
  }
  const offset = "suffix" in found.range ? found.size - found.range.suffix : found.range.offset;
  const length = "suffix" in found.range ? found.range.suffix : found.range.length ?? found.size - offset;
  answer.set("Content-Range", `bytes ${offset}-${offset + length - 1}/${found.size}`);
  answer.set("Content-Length", String(length));
  return new Response(found.body, { status: 206, headers: answer });
}

async function newest(bucket: Bucket) {
  const found = await bucket.get("latest.json");
  return found && await found.json();
}

async function film(request: Request, site: Bindings["SITE"]) {
  const answer = await site.fetch(request), headers = new Headers(answer.headers);
  if (answer.status !== 200) return answer;
  headers.set("Accept-Ranges", "bytes");
  const [, first, last] = request.headers.get("Range")?.match(/^bytes=(\d*)-(\d*)$/) ?? [];
  const same = [null, headers.get("ETag")].includes(request.headers.get("If-Range"));
  if (request.method === "HEAD" || !same || !first && !last) return new Response(answer.body, { headers });
  const body = await answer.arrayBuffer(), size = body.byteLength;
  const from = first ? +first : Math.max(0, size - Number(last)), to = first && last ? Math.min(+last, size - 1) : size - 1;
  headers.set("Content-Range", from > to ? `bytes */${size}` : `bytes ${from}-${to}/${size}`);
  headers.delete("Content-Length");
  return from > to ? new Response(null, { status: 416, headers }) : new Response(body.slice(from, to + 1), { status: 206, headers });
}

export default {
  async fetch(request: Request, { SITE, RELEASES }: Bindings, later: Context) {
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
    const known: Record<string, string | number> = { url: origin + file, sha256, name: latest.name, size: Math.round(size / 1e6) };
    const script = installer.replace(/@(\w+)@/g, (_, word: string) => String(known[word]));
    return new Response(script, { headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": soon } });
  },
};
