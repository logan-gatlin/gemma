import { stat } from "node:fs/promises";
import { basename, dirname, extname, resolve } from "node:path";
import { createTexture } from "@gemma/core";
import { decodeImage, readBytes } from "@gemma/graphics/image-file.js";
import { readGltf } from "./model-gltf.js";
import { readObj, readPly, readStl } from "./model-plain.js";

const readers = { ".glb": readGltf, ".gltf": readGltf, ".obj": readObj, ".stl": readStl, ".ply": readPly };

function average({ data }) {
  const sum = [0, 0, 0], step = 4 * Math.ceil(data.length / 400_000);
  let count = 0;
  for (let i = 0; i < data.length; i += step, count++) for (let k = 0; k < 3; k++) sum[k] += data[i + k] / 255;
  return sum.map(n => n / count);
}

export const stampOf = file => stat(file).then(({ mtimeMs, size }) => mtimeMs + " " + size, () => "");

export async function readModel(path, signal, watchFile) {
  const pictures = new Map(), lacks = new Set(), files = new Map();
  async function watch(path) {
    const file = watchFile(path);
    files.set(file, await stampOf(file));
    return file;
  }
  const place = await watch(path), kind = extname(place), read = readers[kind.toLowerCase()];
  if (!read) throw `This is not a 3D file that Gemma can read, such as a GLB or OBJ: ${path}`;
  const once = (key, make) => {
    if (!pictures.has(key)) pictures.set(key, make());
    return pictures.get(key);
  };
  async function fetch(uri) {
    if (/^data:/i.test(uri)) return new Uint8Array(await (await globalThis.fetch(uri)).arrayBuffer());
    const plain = uri.replaceAll("\\", "/"), file = resolve(dirname(place), URL.canParse("file:///" + plain) ? decodeURIComponent(plain) : plain);
    await watch(file);
    try {
      return await readBytes(file, signal);
    } catch (reason) {
      throw `${reason}: ${uri}`;
    }
  }
  const see = async (load, use) => {
    let name;
    try {
      const bytes = await load();
      if (bytes[0] === 0xab && bytes[1] === 0x4b) name = "Gemma does not read KTX2 pictures";
      return name ? null : await use(bytes);
    } catch (reason) {
      name = typeof reason === "string" ? reason : reason.message;
      return null;
    } finally {
      if (name) lacks.add(name);
    }
  };
  try {
    const bytes = await readBytes(place, signal), name = basename(place, kind), help = {
      fetch, lacks,
      picture: (key, load, opaque) => once("picture " + key, () => see(load, async bytes => {
        const { data, ...size } = await decodeImage(bytes, opaque);
        return createTexture(size, data);
      })),
      average: (key, load) => once("average " + key, () => see(load, async bytes => average(await decodeImage(bytes, true)))),
    };
    const objects = (await (read === readGltf ? read(bytes, help) : read(bytes, name, help))).filter(({ geometry }) => geometry);
    if (!objects.length) throw "This file holds no triangles";
    return { objects, files: [...files], lacks: [...lacks] };
  } catch (reason) {
    signal?.throwIfAborted();
    if (typeof reason === "string") throw reason.includes(path) || reason.includes(": ") ? reason : `${reason}: ${path}`;
    throw reason;
  }
}
