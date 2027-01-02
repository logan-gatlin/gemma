import { test } from "node:test";
import { deepStrictEqual, ok } from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { importScene } from "./model-assimp.ts";
import { readFbx } from "./model-fbx.ts";
import { readPrint } from "./model-print.ts";
import { readUsd, readLegacy } from "./model-usd.ts";
import { glb } from "./model-write-gltf.ts";
import { openGltf } from "./model-sources.ts";
import write from "./model-write.ts";
import type { Part } from "./model-output.ts";

const triangle: Part = {
  name: "Triangle",
  position: Float32Array.of(0, 0, 0, 100, 0, 0, 0, 200, 0),
  normal: Float32Array.of(0, 0, 1, 0, 0, 1, 0, 0, 1),
  placement: { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1], origin: [100, 0, 300] },
  material: { tint: [1, 1, 1, 1], alpha: "Cutout", roughness: 1, metal: 0 },
};

async function binary(ending: string, bytes: Uint8Array, dir: string) {
  if (ending === "glb") return bytes;
  if (ending === "gltf") {
    const json = JSON.parse(new TextDecoder().decode(bytes));
    const data = await readFile(join(dir, json.buffers[0].uri));
    delete json.buffers[0].uri;
    return glb(JSON.stringify(json), data);
  }
  if (ending === "fbx") return readFbx(bytes);
  if (ending === "3mf") return readPrint(bytes, new Set());
  if (ending.startsWith("usd")) return readUsd(bytes, new Set());
  if (ending === "wrl") return readLegacy(bytes, ending, new Set());
  return importScene(bytes, ending);
}

for (const ending of ["glb", "gltf", "obj", "stl", "ply", "off", "3mf", "amf", "usda", "usdz", "fbx", "dae", "3ds", "x3d", "wrl"]) {
  test(ending + " keeps a triangle's size, axes and place", async () => {
    await mkdir("target", { recursive: true });
    const dir = await mkdtemp("target/model-");
    try {
      const { bytes } = await write(ending, { parts: [triangle], warnings: new Set() }, join(dir, "triangle." + ending));
      if (ending === "stl") {
        const bytesOf = Buffer.from(bytes);
        deepStrictEqual(Array.from({ length: 9 }, (_, i) => bytesOf.readFloatLE(96 + 4 * i)), [100, 0, 300, 200, 0, 300, 100, 200, 300]);
        return;
      }
      const data = await binary(ending, Buffer.from(bytes), dir);
      const { json, rest } = openGltf(data);
      const module = "three", { Matrix4, Vector3, Quaternion } = await import(module);
      const points: number[][] = [];
      function walk(i: number, parent: InstanceType<typeof Matrix4>) {
        const node = json.nodes![i];
        const local = node.matrix ? new Matrix4().fromArray(node.matrix) : new Matrix4().compose(
          new Vector3(...node.translation ?? []), new Quaternion(...node.rotation ?? []), new Vector3(...node.scale ?? [1, 1, 1]));
        const world = parent.clone().multiply(local);
        if (node.mesh !== undefined) {
          const id = json.meshes![node.mesh].primitives![0].attributes.POSITION;
          const accessor = json.accessors![id], view = json.bufferViews![accessor.bufferView!];
          const positions = new Float32Array(rest.buffer, rest.byteOffset + (view.byteOffset ?? 0) + (accessor.byteOffset ?? 0), accessor.count * 3);
          for (let k = 0; k < positions.length; k += 3) {
            const v = new Vector3().fromArray(positions, k).applyMatrix4(world);
            points.push([v.x, v.y, v.z].map(n => Math.round(n * 100) || 0));
          }
        }
        for (const child of node.children ?? []) walk(child, world);
      }
      for (const root of json.scenes![0].nodes!) walk(root, new Matrix4());
      deepStrictEqual(points.sort(), [[100, 0, 300], [100, 200, 300], [200, 0, 300]]);
      if (ending === "amf") ok(!json.meshes?.some(mesh => mesh.primitives?.some(p => "COLOR_0" in p.attributes)));
      if (ending === "glb") ok(json.nodes?.some(node => node.name === triangle.name));
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });
}

test("translucent surfaces keep their opacity and picture", async () => {
  await mkdir("target", { recursive: true });
  const dir = await mkdtemp("target/model-");
  const image = { width: 1, height: 1, data: Uint8Array.of(255, 0, 0, 255) };
  try {
    for (const ending of ["glb", "gltf", "fbx"]) {
      const part = { ...triangle, uv: Float32Array.of(0, 0, 1, 0, 0, 1), material: { ...triangle.material, image, tint: [1, 1, 1, 0.25] as const } };
      const { bytes } = await write(ending, { parts: [part], warnings: new Set() }, join(dir, "part." + ending));
      const { json } = openGltf(await binary(ending, Buffer.from(bytes), dir));
      const surface = json.materials![0];
      deepStrictEqual(surface.alphaMode, "BLEND");
      deepStrictEqual(surface.pbrMetallicRoughness?.baseColorFactor?.[3], 0.25);
      const picture = json.images![0];
      if (picture.uri) deepStrictEqual((await readFile(join(dir, picture.uri))).toString("ascii", 1, 4), "PNG");
      else ok(picture.bufferView !== undefined);
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("a 3MF assembly can reuse object numbers across files", async () => {
  const { zipSync, strToU8 } = await import("fflate");
  const main = '<model xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06"><resources><object id="1"><components><component objectid="1" p:path="/3D/Objects/a.model"/><component objectid="1" p:path="/3D/Objects/b.model"/></components></object></resources><build><item objectid="1"/></build></model>';
  const part = (name: string) => strToU8(`<model><resources><object id="1" name="${name}"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources></model>`);
  const archive = zipSync({ "3D/3dmodel.model": strToU8(main), "3D/Objects/a.model": part("Left"), "3D/Objects/b.model": part("Right") });
  const { json } = openGltf(readPrint(archive, new Set()));
  deepStrictEqual(json.nodes?.filter(n => n.mesh !== undefined).map(n => n.name), ["Left", "Right"]);
});

test("model archives reject out-of-folder names and enforce the unpacked size limit", async () => {
  const { archive } = await import("./packed-files.ts");
  const { zipSync } = await import("fflate");
  const { throws } = await import("node:assert/strict");
  const zip = (name: string) => Buffer.from(zipSync({ [name]: new Uint8Array(4096) }));
  throws(() => archive(zip("../part.model"), 1), /unsafe/);
  throws(() => archive(zip("part.model"), 1).get("part.model", 2048), /too large/);
});
