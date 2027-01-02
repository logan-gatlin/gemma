import { collada } from "./model-collada.ts";
import { readPrint } from "./model-print.ts";
import { readLegacy, readUsd } from "./model-usd.ts";
import { attend } from "@gemma/graphics/onnx-job.ts";
import { importScene } from "./model-assimp.ts";
import { readFbx } from "./model-fbx.ts";

export interface Request { readonly ending: string; readonly bytes: Uint8Array }
export interface Answer { readonly data?: Uint8Array; readonly error?: string; readonly warnings?: string[]; readonly screenColors?: boolean }

export async function convert({ ending, bytes }: Request): Promise<Answer> {
  const warnings = new Set<string>();
  try {
    let data: Uint8Array, screenColors = false;
    if (ending === "dae") bytes = await collada(bytes);
    if (ending === "blend" && new TextDecoder().decode(bytes.subarray(0, 7)) !== "BLENDER")
      throw "Gemma reads older Blender files. Export this model as GLB from Blender";
    if (ending === "3mf") data = readPrint(bytes, warnings);
    else if (ending.startsWith("usd")) data = await readUsd(bytes, warnings);
    else if (ending === "fbx") {
      data = await readFbx(bytes);
      screenColors = true;
    } else if (ending === "wrl" || ending === "vrml") {
      try { data = await readLegacy(bytes, ending, warnings); }
      catch { data = await importScene(bytes, ending); screenColors = true; }
    } else {
      try {
        data = await importScene(bytes, ending);
        screenColors = ["dae", "3ds", "x3d", "amf"].includes(ending);
      } catch (error) {
        if (ending === "blend") throw "Gemma reads older Blender files. Export this model as GLB from Blender";
        if (ending !== "dae") throw error;
        data = await readLegacy(bytes, ending, warnings);
      }
    }
    return { data, screenColors, warnings: [...warnings] };
  } catch (reason) {
    return { error: typeof reason === "string" ? reason : "This " + ending.toUpperCase() + " file is damaged or too large" };
  }
}

if (process.send) attend(convert, true);
