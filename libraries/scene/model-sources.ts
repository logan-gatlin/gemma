import type { Gltf } from "./model-gltf.ts";
import { dirname, extname, join, resolve, sep } from "node:path";
import { readFileSync, realpathSync, statSync } from "node:fs";

export function beside(place: string, uri: string) {
  const plain = uri.replaceAll("\\", "/");
  return resolve(dirname(place), URL.canParse("file:///" + plain) ? decodeURIComponent(plain) : plain);
}

export const packs = ["EXT_meshopt_compression", "KHR_meshopt_compression"] as const;
const known = new Set<string>([...packs, "KHR_draco_mesh_compression", "KHR_mesh_quantization", "KHR_texture_transform", "EXT_texture_webp", "KHR_texture_basisu",
  "KHR_lights_punctual", "KHR_materials_variants", "KHR_xmp_json_ld", "KHR_animation_pointer", "KHR_node_visibility"]);

export function openGltf(bytes: Uint8Array) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), parts: Record<number, Uint8Array> = {};
  let text = bytes;
  if (bytes.length > 12 && view.getUint32(0) === 0x676c5446) {
    if (view.getUint32(4, true) !== 2) throw "This is an old glTF file. Gemma reads version 2";
    for (let at = 12; at + 8 <= bytes.length;) {
      const size = view.getUint32(at, true);
      parts[view.getUint32(at + 4, true)] ??= bytes.subarray(at + 8, at + 8 + size);
      at += 8 + size;
    }
    text = parts[0x4e4f534a];
  }
  let json: Gltf | null;
  try { json = JSON.parse(new TextDecoder().decode(text)); } catch { throw "This file is damaged"; }
  if (!json?.asset) throw "This is not a glTF file";
  if (!String(json.asset.version).startsWith("2")) throw "This is an old glTF file. Gemma reads version 2";
  const missing = json.extensionsRequired?.find(name => !known.has(name) && !name.startsWith("KHR_materials_"));
  if (missing) throw `This file needs ${missing}, which Gemma does not read`;
  return { json, rest: parts[0x004e4942] };
}

export const objText = (bytes: Uint8Array) => new TextDecoder().decode(bytes).replaceAll("\\\n", " ").replaceAll("\\\r\n", " ");
export const librariesOf = (all: string) => Array.from(all.matchAll(/^[^\S\n]*mtllib[^\S\n]+(.+)$/gm), match => match[1].trim()).filter(Boolean);
const maps = { map_Kd: "image", map_Pr: "roughness", map_Pm: "metal", norm: "normalMap" } as const, isMap = (word: string): word is keyof typeof maps => Object.hasOwn(maps, word);

export function* materialLines(all: string) {
  let started = false;
  for (const line of all.split(/\r?\n/)) {
    const [word, ...rest] = line.trim().split(/\s+/);
    if (word === "newmtl") started = true;
    if (!started) continue;
    const map = isMap(word) ? { field: maps[word], file: line.trim().replace(/^\S+\s+/, "").replace(/^(-(o|s|t)(\s+-?[\d.]+)+\s+|-(mm\s+\S+\s+\S+|\w+\s+\S+)\s+)*/, "") } : null;
    yield { word, rest, map };
  }
}

export function neighbors(place: string) {
  const root = join(dirname(place), sep), found = new Set<string>();
  function add(uri?: string) {
    if (!uri || /^data:/i.test(uri)) return;
    const file = beside(place, uri);
    if (!file.startsWith(root) || file === place) return;
    const stat = statSync(file, { throwIfNoEntry: false });
    if (stat && (!stat.isFile() || !realpathSync(file).startsWith(root))) return;
    found.add(file);
    return stat && file;
  }
  const ext = extname(place).toLowerCase();
  if (ext === ".obj") {
    for (const name of librariesOf(objText(readFileSync(place)))) {
      const file = add(name);
      if (file) for (const { map } of materialLines(readFileSync(file, "utf8"))) add(map?.file);
    }
  } else if (ext === ".gltf" || ext === ".glb") {
    const { json } = openGltf(readFileSync(place));
    for (const part of [...json.buffers ?? [], ...json.images ?? []]) add(part.uri);
  }
  return [...found];
}
