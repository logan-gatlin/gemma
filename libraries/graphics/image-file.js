import { readFile, stat } from "node:fs/promises";
import { inflateSync } from "node:zlib";
import { fileFault } from "@gemma/core";
import { toSrgb } from "./color-profile.js";
import { isDeep } from "./deep-png.js";

const megapixels = 270, deep = 100;

const reasons = {
  ERR_IMAGE_UNKNOWN_FORMAT: "This is not a picture that Gemma can read, such as a JPEG or PNG",
  ERR_IMAGE_FORMAT_UNSUPPORTED: "This computer cannot read this kind of picture, only others such as JPEG and PNG",
  ERR_IMAGE_DECODE_FAILED: "This picture is damaged",
  ERR_IMAGE_TOO_MANY_PIXELS: `This picture has more than ${megapixels} megapixels`,
};

function unwrap(png) {
  const view = new DataView(png.buffer, png.byteOffset, png.byteLength), parts = [];
  const width = view.getUint32(16), height = view.getUint32(20), row = 4 * width;
  let profile = null;
  for (let at = 8; at < png.length;) {
    const size = view.getUint32(at), name = view.getUint32(at + 4), body = png.subarray(at + 8, at + 8 + size);
    if (name === 0x49444154) parts.push(body);
    if (name === 0x69434350) profile = inflateSync(body.subarray(body.indexOf(0) + 2));
    at += size + 12;
  }
  const rows = inflateSync(Buffer.concat(parts)), data = new Uint8Array(row * height);
  for (let y = 0; y < height; y++) {
    const from = y * (row + 1);
    if (rows[from]) throw Error("Bun has filtered the pixels");
    data.set(rows.subarray(from + 1, from + 1 + row), y * row);
  }
  return { width, height, data, profile };
}

const decode = globalThis[Symbol.for("gemma.image")] ?? (async (bytes, maxPixels) => unwrap(await new Bun.Image(bytes, { maxPixels }).png({ compressionLevel: 0 }).bytes()));

export async function decodeImage(bytes, opaque = false) {
  try {
    const { width, height, data, profile } = await decode(bytes, megapixels * 1e6);
    if (profile) toSrgb(data, profile);
    for (let at = 0; at < data.length; at += 4) {
      if (opaque) data[at + 3] = 255;
      else if (!data[at + 3]) data.fill(0, at, at + 3);
    }
    return { width, height, data };
  } catch (error) {
    throw reasons[error.code] ?? error.message;
  }
}

const waiting = new Map();
let port, serial = 0;

function open() {
  port = globalThis[Symbol.for("gemma.connect")](new URL("./light-worker.js", import.meta.url));
  port.onmessage = ({ data }) => {
    waiting.get(data.id)?.(data);
    waiting.delete(data.id);
  };
  port.addEventListener("close", () => {
    port = undefined;
    for (const answer of waiting.values()) answer({ fault: "The loading stopped" });
    waiting.clear();
  });
}

const kindOf = bytes => bytes.length < 12 ? null : bytes.toString("latin1", 0, 2) === "#?" ? "hdr" : bytes.readUInt32LE(0) === 20000630 ? "exr" : isDeep(bytes) ? "png" : null;

async function readLight(kind, bytes) {
  if (!port) open();
  const { fault, data, ...rest } = await new Promise(answer => {
    waiting.set(++serial, answer);
    port.postMessage({ id: serial, kind, bytes, megapixels: deep });
  });
  if (fault) throw fault;
  return { width: rest.width, height: rest.height, format: "rgba16f", brightest: rest.brightest, data: new Float16Array(data.buffer) };
}

export async function readBytes(path, signal, name = path) {
  try {
    const about = await stat(path);
    if (!about.isFile() && !about.isDirectory()) throw "This is not a file";
    return await readFile(path, { signal });
  } catch (error) {
    throw fileFault(error, name);
  }
}

export async function readImage(path, signal, name = path) {
  const bytes = await readBytes(path, signal, name);
  try {
    const kind = kindOf(bytes);
    return await (kind ? readLight(kind, bytes) : decodeImage(bytes));
  } catch (reason) {
    throw fileFault(reason, name);
  }
}
