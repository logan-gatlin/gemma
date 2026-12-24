import { readFile, stat } from "node:fs/promises";
import { inflateSync } from "node:zlib";
import { fileFault } from "@gemma/core";
import { toSrgb } from "./color-profile.js";

const megapixels = 100;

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

export async function decodeImage(bytes, opaque = false) {
  try {
    const image = new Bun.Image(bytes, { maxPixels: megapixels * 1e6 });
    const { width, height, data, profile } = unwrap(await image.png({ compressionLevel: 0 }).bytes());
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
    return await decodeImage(bytes);
  } catch (reason) {
    throw fileFault(reason, name);
  }
}
