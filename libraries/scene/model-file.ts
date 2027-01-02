import { beside } from "./model-sources.ts";
import { basename, extname } from "node:path";
import type { Kind, Mesh, Vector3 } from "@gemma/core";
import { decodeImage, openFile } from "@gemma/graphics/image-file.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { endings, fileFault, texture, watched } from "@gemma/core/internal.ts";
import { objects as things } from "./shapes.ts";
import { helper } from "@gemma/graphics/onnx-helper.ts";
import type { Reply } from "@gemma/graphics/onnx-job.ts";
import type { Answer } from "./model-import.ts";
import { readGltf } from "./model-gltf.ts";
import { readObj, readPly, readStl, type Help, type Solid } from "./model-plain.ts";

type Load = () => Promise<Uint8Array>;
export type ModelMesh = Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3> }>;
const empty = "This file holds no triangles";
export function kindOf(bytes: Uint8Array, hint: string) {
  const head = new TextDecoder().decode(bytes.subarray(0, 8192)).trimStart();
  if (head.startsWith("glTF") || head.startsWith("{")) return "gltf";
  if (head.startsWith("ply")) return "ply";
  if (head.startsWith("Kaydara FBX Binary") || /FBXHeaderExtension\s*:|^;\s*FBX \d/.test(head)) return "fbx";
  if (head.startsWith("#usda")) return "usda";
  if (head.startsWith("PXR-USDC")) return "usdc";
  if (head.startsWith("PK")) return /\.model|Content_Types/.test(head) ? "3mf" : /\.amf/i.test(head) ? "amf" : "usdz";
  if (head.startsWith("BLENDER")) return "blend";
  if (head.startsWith("FORM")) return "lwo";
  if (head.startsWith("#VRML")) return "wrl";
  if (/^[CNST4]*OFF\b/.test(head)) return "off";
  if (/<COLLADA\b/i.test(head)) return "dae";
  if (/<X3D\b/i.test(head)) return "x3d";
  if (/<amf\b/i.test(head)) return "amf";
  if (bytes[0] === 77 && bytes[1] === 77) return "3ds";
  if (bytes.length >= 84 && 84 + 50 * new DataView(bytes.buffer, bytes.byteOffset).getUint32(80, true) === bytes.length || /^solid\b/.test(head)) return "stl";
  if (/^\s*(?:v|vn|vt|f|mtllib)\s/m.test(head)) return "obj";
  return hint;
}

async function converted(ending: string, bytes: Uint8Array, signal: AbortSignal, help: Help) {
  if (!endings.Models.includes(ending)) throw "This is not a 3D file that Gemma can read, such as a GLB or OBJ";
  if (!Reflect.has(globalThis, Symbol.for("gemma.program"))) throw "A web page can't read " + ending.toUpperCase() + " models yet";
  const answer = await new Promise<Answer>((resolve, reject) => {
    const child = helper<Reply<Answer>>(new URL("./model-import.ts", import.meta.url), {
      signal, heard: ({ result, error }) => result ? resolve(result) : reject(error), ended: () => reject("The model could not be opened"),
    });
    const timer = setTimeout(() => child.kill("SIGKILL"), 60_000);
    void child.exited.finally(() => clearTimeout(timer));
    child.send({ ending, bytes });
  });
  if (!answer.data) throw answer.error ?? empty;
  for (const warning of answer.warnings ?? []) help.lacks.add(warning);
  const packed = bytes[0] === 80 && bytes[1] === 75;
  return readGltf(answer.data, { ...help, fetch(uri) {
    if (packed && !/^data:/i.test(uri)) throw "This file is missing from the model archive";
    return help.fetch(uri);
  } }, answer.screenColors);
}

export async function readModel(path: string, signal: AbortSignal) {
  const pictures = new Map<string, Promise<unknown>>(), lacks = new Set<unknown>(), files = new Map<string, string>();
  function watch(path: string) {
    const [file, stamp] = watched(path);
    files.set(file, stamp);
    return file;
  }
  const place = watch(path), kind = extname(place);
  const once = <T,>(key: string, make: () => Promise<T>) => {
    const known = pictures.get(key) as Promise<T> | undefined, made = known ?? make();
    if (!known) pictures.set(key, made);
    return made;
  };
  let remaining = 512 * 1024 * 1024;
  function reserve(size: number) {
    if ((remaining -= size) < 0) throw "A model and its files can be at most 512 MB together";
  }
  async function fetch(uri: string) {
    if (/^data:/i.test(uri)) {
      reserve(Math.ceil(uri.length * 0.75));
      return new Uint8Array(await (await globalThis.fetch(uri)).arrayBuffer());
    }
    const file = beside(place, uri);
    watch(file);
    try { return await (await openFile(file, signal, reserve)).slice(); }
    catch (reason) { throw fileFault(reason, uri); }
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
    const file = await openFile(place, signal, reserve).catch(reason => { throw fileFault(reason, path.trim()); });
    const bytes = await file.slice(), ending = kindOf(bytes, kind.slice(1).toLowerCase()), name = basename(place, kind), help: Help = {
      fetch, lacks,
      picture: (key, load, opaque) => once("picture " + key, () => see(load, async bytes => fromRecord(texture(), await decodeImage(bytes, opaque)))),
      pixels: (key, load, use) => once("pixels " + key, () => see(load, async bytes => use(await decodeImage(bytes, true)))),
    };
    const parts = ending === "gltf" || ending === "glb" || ending === "vrm" ? await readGltf(bytes, help)
      : ending === "obj" ? await readObj(bytes, name, help) : ending === "stl" ? readStl(bytes, name)
      : ending === "ply" ? readPly(bytes, name) : await converted(ending, bytes, signal, help);
    const objects = parts.filter((solid): solid is Solid & { readonly geometry: ModelMesh } => !!solid.geometry).map(things.from);
    if (!objects.length) throw empty;
    return { objects, files: [...files], lacks: [...lacks] };
  } catch (reason) {
    signal?.throwIfAborted();
    if (typeof reason === "string") throw reason.includes(path) || reason.includes(": ") ? reason : `${reason}: ${path}`;
    throw `This model is damaged or too large: ${path}`;
  }
}
