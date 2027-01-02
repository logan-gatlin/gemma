import { printModel } from "./model-print.ts";
import { writeUsd } from "./model-write-usd.ts";
import { exportScene } from "./model-assimp.ts";
import type { FileWriter } from "@gemma/core/internal.ts";
import { expand } from "./expand.ts";
import { neighborsOf, verticesOf, type Snapshot, type Part } from "./model-output.ts";
import { writeGltf } from "./model-write-gltf.ts";
import { writeObj, writeOff, writePly, writeStl, writeVrml } from "./model-write-plain.ts";

function prepare(part: Part, instancing: boolean): Part {
  if (!part.instances) return part;
  const { rows, row } = part.instances;
  if (instancing && rows.every((n, i) => i % row === 3 ? n === 1 : i % row !== 19 || !n)) return part;
  const count = verticesOf(part), widths = { position: 3, normal: part.normal ? 3 : 0, uv: part.uv ? 2 : 0, color: part.color ? part.color.length / count : 0 };
  const data = expand(rows, row, count, 1, widths, name => part[name as keyof typeof widths]!);
  return { ...part, position: data.position, normal: data.normal, uv: data.uv, color: data.color, instances: undefined };
}

const write: FileWriter<Snapshot> = async (ending, { parts, warnings }, path) => {
  const scene = { parts: parts.map(part => prepare(part, ending === "glb" || ending === "gltf")), warnings };
  const { beside, publish } = neighborsOf(path);
  const bytes = ending === "glb" ? writeGltf(scene) : ending === "gltf" ? writeGltf(scene, beside)
    : ending === "obj" ? writeObj(scene, beside) : ending === "stl" ? writeStl(scene)
    : ending === "ply" ? writePly(scene) : ending === "off" ? writeOff(scene)
    : ending === "3mf" || ending === "amf" ? printModel(scene, ending === "amf")
    : ending === "usdz" ? writeUsd(scene) : ending === "usd" || ending === "usda" ? writeUsd(scene, beside)
    : ["x3d", "wrl", "vrml"].includes(ending) ? writeVrml(scene, beside, ending === "x3d")
    : ["fbx", "dae", "3ds"].includes(ending) ? await exportScene(scene, ending, beside) : undefined;
  if (!bytes) throw "Choose a model format.";
  await publish();
  return { bytes, warning: [...scene.warnings].join(" ") || undefined };
};
export default write;
