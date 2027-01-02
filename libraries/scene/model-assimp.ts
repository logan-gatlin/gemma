import type { Beside, Snapshot } from "./model-output.ts";
import { spaces } from "@gemma/core/internal.ts";
import { inPlace, textured } from "./model-output.ts";
import { glb, writeGltf } from "./model-write-gltf.ts";
import { unzip } from "./model-archive.ts";
import { openGltf } from "./model-sources.ts";

interface Files { AddFile(name: string, bytes: Uint8Array): void; delete(): void }
interface Result {
  IsSuccess(): boolean; FileCount(): number; delete(): void;
  GetFile(index: number): { GetPath(): string; GetContent(): Uint8Array };
}
interface Assimp {
  readonly FileList: new () => Files;
  ConvertFileList(files: Files, kind: string): Result;
}
type Start = (options: { printErr(): void; print(): void }) => Promise<Assimp>;

async function convert(bytes: Uint8Array, from: string, to: string) {
  const module = from === "glb" ? "@taucad/assimpjs/exporter" : "@taucad/assimpjs/all";
  const start: Start = (await import(module)).default;
  const assimp = await start({ printErr() {}, print() {} });
  const list = new assimp.FileList();
  let result: Result | undefined;
  try {
    list.AddFile("model." + from, bytes);
    result = assimp.ConvertFileList(list, to);
    if (!result.IsSuccess() || !result.FileCount()) throw "The model could not be converted.";
    const files = new Map<string, Uint8Array>();
    for (let i = 0; i < result.FileCount(); i++) {
      const file = result.GetFile(i);
      files.set(file.GetPath(), file.GetContent().slice());
    }
    return files;
  } finally {
    result?.delete();
    list.delete();
  }
}

export async function importScene(bytes: Uint8Array, ending: string) {
  if (ending === "amf" && bytes[0] === 80 && bytes[1] === 75) {
    const item = Object.entries(unzip(bytes)).find(([name]) => name.toLowerCase().endsWith(".amf"));
    if (!item) throw "There is no AMF model in this archive";
    bytes = item[1];
  }
  if (["amf", "x3d"].includes(ending) && /<!ENTITY|<!DOCTYPE[^>]*\[/i.test(new TextDecoder().decode(bytes)))
    throw "XML declarations with entities are not supported";
  if (ending === "wrl" || ending === "vrml") {
    const text = new TextDecoder().decode(bytes);
    bytes = Buffer.from(text.replace(/(\burl\s*\[?\s*")([^"]+)"/gi, (_, start, name) => start + name.replaceAll(" ", "%20") + '"'));
  }
  let opacities: number[] | undefined;
  if (ending === "x3d") {
    const text = new TextDecoder().decode(bytes).replace(/<!--.*?-->/gs, "");
    opacities = Array.from(text.matchAll(/<Material\b[^>]*>/gi), ([tag]) => {
      const value = /\btransparency\s*=\s*["']([^"']+)/i.exec(tag)?.[1];
      return value ? 1 - Number(value) : 1;
    });
    bytes = Buffer.from(text.replace(/(<ImageTexture\b[^>]*?\burl\s*=\s*)(['"])(.*?)\2/gis, (_, start, quote, urls) => {
      const paths = urls.replaceAll("&quot;", '"').replaceAll("&apos;", "'");
      const first = /^["']([^"']+)/.exec(paths.trim())?.[1] ?? paths;
      return start + quote + first.replaceAll(" ", "%20") + quote;
    }));
  }
  const files = await convert(bytes, ending === "vrml" ? "wrl" : ending, "glb2");
  const data = [...files.values()][0];
  if (opacities?.some(a => a < 1)) {
    const { json, rest } = openGltf(data);
    if (json.materials?.length !== opacities.length) return data;
    const materials = json.materials.map((material, i) => {
      const a = opacities[i], pbr = material.pbrMetallicRoughness;
      if (!(a >= 0 && a < 1) || material.alphaMode !== "BLEND") return material;
      const [r, g, b] = pbr?.baseColorFactor ?? [1, 1, 1];
      return { ...material, pbrMetallicRoughness: { ...pbr, baseColorFactor: [r, g, b, a] } };
    });
    return glb(JSON.stringify({ ...json, materials }), rest);
  }
  if (ending === "amf") {
    const { json, rest } = openGltf(data);
    const painted = /<color\b/i.test(new TextDecoder().decode(bytes));
    if (!painted) for (const mesh of json.meshes ?? []) for (const { attributes } of mesh.primitives ?? []) Reflect.deleteProperty(attributes, "COLOR_0");
    const materials = json.materials?.map(material => material.name === "DefaultMaterial" ? { pbrMetallicRoughness: { metallicFactor: 0 } } : material);
    return glb(JSON.stringify({ ...json, materials }), rest);
  }
  if (ending !== "blend") return data;
  const { json, rest } = openGltf(data);
  const nodes = [...json.nodes ?? []], children = json.scenes?.[json.scene ?? 0]?.nodes;
  const root = nodes.push({ children, rotation: [-Math.SQRT1_2, 0, 0, Math.SQRT1_2] }) - 1;
  return glb(JSON.stringify({ ...json, nodes, scene: 0, scenes: [{ nodes: [root] }] }), rest);
}

export async function exportScene(scene: Snapshot, ending: string, beside: Beside) {
  const parts = ending === "fbx" ? scene.parts.map(part => ({
    ...part,
    placement: { ...part.placement, origin: part.placement.origin.map(n => n * 100) as [number, number, number] },
  })) : ending === "3ds" ? scene.parts.map(part => {
    const { position, normal } = inPlace(part);
    const upright = (data: Float32Array) => data.map((n, i) => i % 3 === 1 ? -data[i + 1] : i % 3 === 2 ? data[i - 1] : n);
    return { ...part, position: upright(position), normal: upright(normal), placement: spaces.identity(3) };
  }) : scene.parts;
  let source = writeGltf({ ...scene, parts }, undefined, true);
  if (ending === "fbx") {
    const { json, rest } = openGltf(source);
    const nodes = [...json.nodes ?? []], root = nodes.push({ children: json.scenes?.[0].nodes }) - 1;
    const images = json.images?.map(({ bufferView }) => {
      const { byteOffset = 0, byteLength } = json.bufferViews![bufferView];
      return { uri: beside("png", rest.subarray(byteOffset, byteOffset + byteLength)) };
    });
    source = glb(JSON.stringify({ ...json, images, nodes, scenes: [{ nodes: [root] }] }), rest);
  }
  const files = await convert(source, "glb", ending === "dae" ? "collada" : ending);
  const main = [...files.keys()].find(name => name.endsWith("." + ending)) ?? [...files.keys()].at(-1)!;
  const data = files.get(main)!;
  if (parts.some(part => textured(part) || part.color || part.material.metal !== 0 || part.material.roughness !== 1))
    scene.warnings.add("Some colors, textures and shine may look different in " + ending.toUpperCase() + ".");
  if (ending !== "dae") return data;
  let text = new TextDecoder().decode(data);
  for (const [name, bytes] of files) if (name !== main) text = text.replaceAll(name.split("/").at(-1)!, beside("png", bytes));
  return text;
}
