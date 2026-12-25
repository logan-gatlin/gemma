const scripts = { "/*": " 'wasm-unsafe-eval'", "/docs/*": " blob: 'wasm-unsafe-eval'", "/docs/engine/*": " 'unsafe-eval'" };
const policy = more => [
  "default-src 'none'", `script-src 'self'${more}`, "worker-src 'self'", "connect-src 'self'", "img-src 'self' data:", "media-src 'self'", "font-src 'self'",
  "style-src 'self' 'unsafe-inline'", "base-uri 'none'", "form-action 'none'", "frame-ancestors 'self'",
].join("; ");
const always = {
  "Permissions-Policy": ["camera", "microphone", "geolocation", "display-capture", "midi", "usb", "serial", "hid", "bluetooth"].map(name => name + "=()").join(", "),
  "Referrer-Policy": "same-origin",
  "X-Content-Type-Options": "nosniff",
};

const lines = told => Object.entries(told).map(([name, value]) => `  ${name}: ${value}\n`).join("");

export const headers = Object.entries(scripts).map(([place, more], i) => `${place}\n` + (i ? "  ! Content-Security-Policy\n" : lines(always)) + lines({ "Content-Security-Policy": policy(more) })).join("\n");
export const sent = path => ({ ...always, "Content-Security-Policy": policy(scripts[Object.keys(scripts).findLast(place => path.startsWith(place.slice(0, -1)))]) });
