import { createHash } from "node:crypto";

const scripts = { "/*": " blob: 'wasm-unsafe-eval'", "/docs/engine/*": " 'unsafe-eval'" };
const policy = more => [
  "default-src 'none'", `script-src 'self'${more}`, "worker-src 'self'", "connect-src 'self'", "img-src 'self' data:", "media-src 'self'", "font-src 'self' data:",
  "style-src 'self' 'unsafe-inline'", "base-uri 'none'", "form-action 'none'", "frame-ancestors 'self'",
].join("; ");
const always = {
  "Permissions-Policy": ["camera", "microphone", "geolocation", "display-capture", "midi", "usb", "serial", "hid", "bluetooth"].map(name => name + "=()").join(", "),
  "Referrer-Policy": "same-origin",
  "X-Content-Type-Options": "nosniff",
};

const lines = told => Object.entries(told).map(([name, value]) => `  ${name}: ${value}\n`).join("");
const hashes = html => [...html.matchAll(/<script(?![^>]*(?: src=|application\/json))[^>]*>([^]*?)<\/script>/g)].map(([, code]) => ` 'sha256-${createHash("sha256").update(code).digest("base64")}'`).join("");

const lasts = { "/art/*": "public, max-age=3600, stale-while-revalidate=604800", "/cards/*": "public, max-age=3600, stale-while-revalidate=604800", "/does/*": "public, max-age=3600, stale-while-revalidate=604800", "/docs/prints/*": "public, max-age=31536000, immutable" };
export const headers = [
  ...Object.entries(scripts).map(([place, more], i) => `${place}\n` + (i ? "  ! Content-Security-Policy\n" : lines(always)) + lines({ "Content-Security-Policy": policy(more) })),
  ...Object.entries(lasts).map(([place, life]) => `${place}\n` + lines({ "Cache-Control": life })),
].join("\n");
export const sent = (path, html = "") => ({ ...always, "Content-Security-Policy": policy(scripts[Object.keys(scripts).findLast(place => path.startsWith(place.slice(0, -1)))] + hashes(html)) });
