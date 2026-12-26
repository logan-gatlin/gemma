import { stat } from "node:fs/promises";
import { basename, dirname, extname, resolve } from "node:path";
import { createTexture, type Mesh } from "@gemma/core";
import { decodeImage, readBytes } from "@gemma/graphics/image-file.ts";
import { readGltf } from "./model-gltf.ts";
import { readObj, readPly, readStl, type Help, type Solid } from "./model-plain.ts";

type Load = () => Promise<Uint8Array>;
const empty = "This file holds no triangles";
const readers: Readonly<Partial<Record<string, (bytes: Uint8Array, name: string, help: Help) => Promise<Solid[]> | Solid[]>>> = { ".glb": (bytes, _, help) => readGltf(bytes, help), ".gltf": (bytes, _, help) => readGltf(bytes, help), ".obj": readObj, ".stl": readStl, ".ply": readPly };

export const stampOf = (file: string) => stat(file).then(({ mtimeMs, size }) => mtimeMs + " " + size, () => "");

export async function readModel(path: string, signal: AbortSignal, watchFile: (path: string) => string) {
  const pictures = new Map<string, Promise<unknown>>(), lacks = new Set<unknown>(), files = new Map<string, string>();
  async function watch(path: string) {
    const file = watchFile(path);
    files.set(file, await stampOf(file));
    return file;
  }
  const place = await watch(path), kind = extname(place), read = readers[kind.toLowerCase()];
  if (!read && files.get(place)) throw `This is not a 3D file that Gemma can read, such as a GLB or OBJ: ${path}`;
  const once = <T,>(key: string, make: () => Promise<T>) => {
    const known = pictures.get(key) as Promise<T> | undefined, made = known ?? make();
    if (!known) pictures.set(key, made);
    return made;
  };
  async function fetch(uri: string) {
    if (/^data:/i.test(uri)) return new Uint8Array(await (await globalThis.fetch(uri)).arrayBuffer());
    const plain = uri.replaceAll("\\", "/"), file = resolve(dirname(place), URL.canParse("file:///" + plain) ? decodeURIComponent(plain) : plain);
    await watch(file);
    return readBytes(file, signal, uri);
  }
  const see = async <T,>(load: Load, use: (bytes: Uint8Array) => Promise<T>) => {
    let name: string | undefined;
    try {
      const bytes = await load();
      if (bytes[0] === 0xab && bytes[1] === 0x4b) name = "Gemma does not read KTX2 pictures";
      return name ? null : await use(bytes);
    } catch (reason) {
      name = typeof reason === "string" ? reason : (reason as Error).message;
      return null;
    } finally {
      if (name) lacks.add(name);
    }
  };
  try {
    const bytes = await readBytes(place, signal, path.trim()), name = basename(place, kind), help: Help = {
      fetch, lacks,
      picture: (key, load, opaque) => once("picture " + key, () => see(load, async bytes => {
        const { data, ...size } = await decodeImage(bytes, opaque);
        return createTexture(size, data);
      })),
      pixels: (key, load, use) => once("pixels " + key, () => see(load, async bytes => use(await decodeImage(bytes, true)))),
    };
    if (!read) throw empty;
    const objects = (await read(bytes, name, help)).filter((solid): solid is Solid & { readonly geometry: Mesh } => !!solid.geometry);
    if (!objects.length) throw empty;
    return { objects, files: [...files], lacks: [...lacks] };
  } catch (reason) {
    signal?.throwIfAborted();
    if (typeof reason === "string") throw reason.includes(path) || reason.includes(": ") ? reason : `${reason}: ${path}`;
    throw reason;
  }
}
