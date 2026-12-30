import { beside } from "./model-sources.ts";
import { basename, extname } from "node:path";
import type { Kind, Mesh, Vector3 } from "@gemma/core";
import { decodeImage, readBytes } from "@gemma/graphics/image-file.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { texture, watched } from "@gemma/core/internal.ts";
import { objects as things } from "./shapes.ts";
import { readGltf } from "./model-gltf.ts";
import { readObj, readPly, readStl, type Help, type Solid } from "./model-plain.ts";

type Load = () => Promise<Uint8Array>;
export type ModelMesh = Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3> }>;
const empty = "This file holds no triangles";
const readers: Readonly<Partial<Record<string, (bytes: Uint8Array, name: string, help: Help) => Promise<Solid[]> | Solid[]>>> = { ".glb": (bytes, _, help) => readGltf(bytes, help), ".gltf": (bytes, _, help) => readGltf(bytes, help), ".obj": readObj, ".stl": readStl, ".ply": readPly };

export async function readModel(path: string, signal: AbortSignal) {
  const pictures = new Map<string, Promise<unknown>>(), lacks = new Set<unknown>(), files = new Map<string, string>();
  function watch(path: string) {
    const [file, stamp] = watched(path);
    files.set(file, stamp);
    return file;
  }
  const place = watch(path), kind = extname(place), read = readers[kind.toLowerCase()];
  if (!read && files.get(place)) throw `This is not a 3D file that Gemma can read, such as a GLB or OBJ: ${path}`;
  const once = <T,>(key: string, make: () => Promise<T>) => {
    const known = pictures.get(key) as Promise<T> | undefined, made = known ?? make();
    if (!known) pictures.set(key, made);
    return made;
  };
  async function fetch(uri: string) {
    if (/^data:/i.test(uri)) return new Uint8Array(await (await globalThis.fetch(uri)).arrayBuffer());
    const file = beside(place, uri);
    watch(file);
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
      picture: (key, load, opaque) => once("picture " + key, () => see(load, async bytes => fromRecord(texture(), await decodeImage(bytes, opaque)))),
      pixels: (key, load, use) => once("pixels " + key, () => see(load, async bytes => use(await decodeImage(bytes, true)))),
    };
    if (!read) throw empty;
    const objects = (await read(bytes, name, help)).filter((solid): solid is Solid & { readonly geometry: ModelMesh } => !!solid.geometry).map(things.from);
    if (!objects.length) throw empty;
    return { objects, files: [...files], lacks: [...lacks] };
  } catch (reason) {
    signal?.throwIfAborted();
    if (typeof reason === "string") throw reason.includes(path) || reason.includes(": ") ? reason : `${reason}: ${path}`;
    throw reason;
  }
}
