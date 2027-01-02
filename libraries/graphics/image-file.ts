import { readFile, stat } from "node:fs/promises";
import { inflateSync } from "node:zlib";
import type { Size, Table } from "@gemma/core";
import { fileFault, imageFile } from "@gemma/core/internal.ts";
import { toSrgb } from "./color-profile.ts";
import { isDeep } from "./deep-png.ts";
import type { Answer, Kind, Reader } from "./light-worker.ts";

interface Decoded { readonly width: number; readonly height: number; readonly data: Uint8Array; readonly profile?: Buffer | null }
type Decode = (bytes: Uint8Array, maxPixels: number) => Promise<Decoded>;
const megapixels = 270, deep = 100;

const reasons: Table<string> = {
  ERR_IMAGE_UNKNOWN_FORMAT: "This is not a picture that Gemma can read, such as a JPEG or PNG",
  ERR_IMAGE_FORMAT_UNSUPPORTED: "This computer cannot read this kind of picture, only others such as JPEG and PNG",
  ERR_IMAGE_DECODE_FAILED: "This picture is damaged",
  ERR_IMAGE_TOO_MANY_PIXELS: `This picture has more than ${megapixels} megapixels`,
};

function unwrap(png: Uint8Array): Decoded {
  const view = new DataView(png.buffer, png.byteOffset, png.byteLength), parts: Uint8Array[] = [];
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

const decode: Decode = Reflect.get(globalThis, Symbol.for("gemma.image")) ?? (async (bytes, maxPixels) => unwrap(await new Bun.Image(bytes, { maxPixels }).png({ compressionLevel: 0 }).bytes()));

export async function decodeImage(bytes: Uint8Array, opaque = false) {
  try {
    const { width, height, data, profile } = await decode(bytes, megapixels * 1e6);
    if (profile) toSrgb(data, profile);
    for (let at = 0; at < data.length; at += 4) {
      if (opaque) data[at + 3] = 255;
      else if (!data[at + 3]) data.fill(0, at, at + 3);
    }
    return { width, height, data };
  } catch (error) {
    const { code = "", message } = error as NodeJS.ErrnoException;
    throw reasons[code] ?? message;
  }
}

const waiting = new Map<number, (answer: Answer) => void>();
let port: Reader | undefined, serial = 0;

function open() {
  const made: Reader = Reflect.get(globalThis, Symbol.for("gemma.connect"))(new URL("./light-worker.ts", import.meta.url));
  made.onmessage = ({ data }) => {
    waiting.get(data.id)?.(data);
    waiting.delete(data.id);
  };
  made.addEventListener("close", () => {
    port = undefined;
    for (const answer of waiting.values()) answer({ fault: "The loading stopped" });
    waiting.clear();
  });
  return made;
}

const kindOf = (bytes: Buffer): Kind | null => bytes.length < 12 ? null : bytes.toString("latin1", 0, 2) === "#?" ? "hdr" : bytes.readUInt32LE(0) === 20000630 ? "exr" : isDeep(bytes) ? "png" : null;

async function readLight(kind: Kind, bytes: Buffer) {
  const reader = port ??= open();
  const answer = await new Promise<Answer>(answer => {
    waiting.set(++serial, answer);
    reader.postMessage({ id: serial, kind, bytes, megapixels: deep });
  });
  if (answer.fault !== undefined) throw answer.fault;
  const { width, height, brightest, clipped, data } = answer;
  return { width, height, brightest, clipped, data: new Float16Array(data.buffer) };
}

export async function openFile(path: string, signal?: AbortSignal, budget?: (size: number) => void) {
  const info = await stat(path), { size } = info;
  if (info.isDirectory()) throw { code: "EISDIR" };
  if (!info.isFile()) throw "This is not a file";
  const native = Reflect.has(globalThis, Symbol.for("gemma.program"));
  let bytes: Buffer | undefined;
  async function slice(at = 0, length = size) {
    signal?.throwIfAborted();
    budget?.(native ? length : size);
    if (native && (budget || length < size)) {
      const part = await Bun.file(path).slice(at, at + length).arrayBuffer();
      signal?.throwIfAborted();
      return Buffer.from(part);
    }
    bytes ??= await readFile(path, { signal });
    return bytes.subarray(at, at + length);
  }
  return { size, slice, resident: native ? 0 : size };
}

export async function readBytes(path: string, signal?: AbortSignal, name = path) {
  try {
    return await (await openFile(path, signal)).slice();
  } catch (error) {
    throw fileFault(error, name);
  }
}

export async function readImage(path: string, signal?: AbortSignal, name = path): Promise<Size & { readonly data: Uint8Array | Float16Array; readonly brightest?: number; readonly clipped?: boolean; readonly cameraJpeg?: boolean }> {
  try {
    const file = await openFile(path, signal);
    if (file.size > 1 << 30) throw "Gemma reads pictures up to one gigabyte.";
    const head = await file.slice(0, 64);
    const kind = kindOf(head);
    const simple = /^(?:\xff\xd8|\x89PNG|BM|GIF8|RIFF....WEBP)/s.test(String.fromCharCode(...head.subarray(0, 12)));
    if (!kind && !simple) return await imageFile(path, signal);
    const bytes = await file.slice();
    return await (kind ? readLight(kind, bytes) : decodeImage(bytes));
  } catch (reason) {
    throw fileFault(reason, name);
  }
}
