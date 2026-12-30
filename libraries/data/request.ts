import { all, warn, type Picture, type Table } from "@gemma/core";
import { internal, plugged, mediaIn, pixelsAs, played, playPress, request, rises, type ServiceCall } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { page, width } from "./page.ts";
import { decode, holdsKey, isAddress } from "./texts.ts";

function picture(image: Picture) {
  const { width, height } = image, pixels = pixelsAs(image, "rgba8");
  return async () => {
    const { crc32, deflate } = process.getBuiltinModule("node:zlib");
    const chunk = (name: string, bytes: Uint8Array) => {
      const block = Buffer.allocUnsafe(bytes.length + 12);
      block.writeUInt32BE(bytes.length);
      block.write(name, 4);
      block.set(bytes, 8);
      block.writeUInt32BE(crc32(block.subarray(4, -4)), block.length - 4);
      return block;
    };
    const head = Buffer.alloc(13), stride = 4 * width, rows = Buffer.alloc((stride + 1) * height);
    head.writeUInt32BE(width);
    head.writeUInt32BE(height, 4);
    head.set([8, 6], 8);
    for (let y = 0; y < height; y++) rows.set(pixels.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
    const data = await new Promise<Buffer>((done, fail) => deflate(rows, { level: 3 }, (error, bytes) => error ? fail(error) : done(bytes)));
    return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", head), chunk("IDAT", data), chunk("IEND", Buffer.alloc(0))]);
  };
}

function refused(status: number) {
  if (status === 401 || status === 403) return `Access denied (${status}). Check the key.`;
  if (status === 404) return "Address not found (404).";
  if (status === 429) return "Too many requests (429). Try later.";
  if (status >= 500) return `The service failed (${status}).`;
  if (status >= 300 && status < 400) return "Use the final address. This one redirects.";
  return `The service refused the request (${status}).`;
}

function prepare(address: string, method: string, body: unknown, fields: Table<unknown> | null | undefined): ServiceCall {
  const url = isAddress(address) && URL.parse(address);
  if (!url) throw "Enter an http:// or https:// address.";
  if (url.username || url.password) throw "Connect a record to Headers for the key.";
  if (fields === null) throw "The headers are missing.";
  const headers = new Headers();
  for (const [name, value] of Object.entries(fields ?? {})) {
    if (typeof value !== "string" && typeof value !== "number" && typeof value !== "boolean") throw "Each header needs a value.";
    try { headers.set(name, String(value)); }
    catch { throw "Check the header names and values."; }
  }
  const image = mediaIn(body, false) === "texture";
  if (!image && mediaIn(body)) throw "Send a picture on its own.";
  const png = image && picture(body as Picture), words = typeof body === "string", text = words ? body : png || body == null ? undefined : JSON.stringify(body);
  if (!headers.has("content-type") && method !== "GET") headers.set("Content-Type", image ? "image/png" : words ? "text/plain; charset=utf-8" : "application/json");
  return async stop => {
    const signal = AbortSignal.any([stop, AbortSignal.timeout(120_000)]);
    try {
      const data = png ? await png() : text;
      signal.throwIfAborted();
      const reply = await fetch(url, { method, headers, body: data, signal, redirect: "manual" });
      if (!reply.ok) {
        await reply.body?.cancel();
        throw refused(reply.status);
      }
      const parts: Uint8Array[] = [];
      let size = 0;
      for await (const part of reply.body ?? []) {
        if ((size += part.length) > 16e6) throw "The answer is larger than 16 MB.";
        parts.push(part);
      }
      const type = reply.headers.get("content-type") ?? "", mime = type.split(";")[0].trim().toLowerCase();
      if (size && mime && !mime.startsWith("text/") && !/(?:\/|\+)(?:json|xml|javascript|x-ndjson|x-www-form-urlencoded|yaml)$/.test(mime)) throw "The answer isn't text.";
      const charset = type.match(/charset="?([^\s;"]+)/i)?.[1];
      return decode(Buffer.concat(parts), charset, true);
    } catch (error) {
      if (signal.aborted) throw "The service took too long to reply.";
      throw typeof error === "string" ? error : `${url.host} can't be reached.`;
    }
  };
}

type Row = {
  /** Where to send the request, starting with http:// or https://. */
  address: string | null;
  /** Text, a record sent as JSON or a picture sent as PNG. */
  body: string | Table<unknown> | Picture | null;
  /** A record of headers, which can take keys from a file to keep them out of the project. */
  headers?: Table<unknown> | null;
  /** Send once when this turns on, replacing any request on its way. */
  send: boolean | null;
};

type Result = {
  /** The last successful reply, even while waiting or after a failure. */
  text: string | null;
  /** On while waiting for the service to answer. */
  waiting: boolean | null;
};

export default class Request {
  static meta = {
    name: "Request", accent: "#9bd3a6",
    description: "Send a message to a web service and keep its reply",
    tags: ["http", "https", "url", "post", "get", "put", "patch", "delete", "fetch", "api", "web client", "headers", "json", "upload", "server", "send"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 5h14l-3-3m3 3-3 3M16 13H2l3-3m-3 3 3 3"/>
    </svg>`,
  };
  static [internal] = { plays: ["address", "method", "body", "headers"] };
  method: "POST" | "GET" | "PUT" | "PATCH" | "DELETE" = "POST";
  address = "";
  body = "";
  send = false;
  sent: (boolean | null)[] = [];
  errors: (string | null)[] = [];

  execute(given: readonly Row[]): Result[] {
    const { method } = this;
    this.errors.length = this.sent.length = given.length;
    return given.map((row, i) => {
      const address = row.address?.trim() ?? "", send = rises(row, { send: this.sent[i] }, "send") || played() === i + 1;
      this.sent[i] = row.send;
      const { text, waiting, error } = request(address, send ? () => {
        const { headers } = row, body = method === "GET" ? undefined : row.body;
        if (method !== "GET" && body == null) throw "The body is missing.";
        return prepare(address, method, body, headers);
      } : undefined, i);
      this.errors[i] = error;
      if (error) warn(given.length > 1 ? "Item " + (i + 1) + ": " + error : error);
      return { text, waiting };
    });
  }

  display({ address }: Row) {
    const { method } = this, { outputs, index } = all<Request>(), error = this.errors[index], { text, waiting } = outputs[index] ?? {};
    const paper = page(text ?? "", { rows: 5 }, (p, y) => {
      const color = waiting ? "hand" : error ? "fault" : "cable";
      p.show(!!waiting || !!error || text != null, 5, y, 24, 31, { color });
      p.show(waiting ? "Waiting…" : error || (text != null ? "Received" : "Ready"), 32, y, width - 122, 31, { align: "start", size: 13, color });
      p.show("Send", width - 83, y, 83, 31, { fill: "key", onPress: playPress(index + 1) });
    });
    const warning = !plugged("address") && holdsKey(address?.trim() ?? "") && canvas(width, 26, p => {
      p.rect(0, 0, width, 26, "glass");
      p.show("This key gets saved with the project", 0, 0, width, 26, { color: "hand", size: 13 });
    });
    const face = plate(paper.ports({ output: "text", at: 0.35 }).ports({ input: "send", output: "waiting", at: 0.87 }),
      field("address", { hint: "https://…" }), warning, method !== "GET" && field("body"),
      field("method", { label: "" }).ports({ input: "headers" }));
    return method === "GET" ? face.hide("body") : face;
  }
}
