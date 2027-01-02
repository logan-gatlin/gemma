import type { Mesh, Picture } from "@gemma/core";
import { spaces, type WriteJob } from "@gemma/core/internal.ts";
import { about, pixelsAs } from "@gemma/graphics/pass.ts";
import { placedOf, recipeOf, type Solid } from "./copies.ts";
import { isMesh, allOf } from "./moved.ts";
import { row } from "./on-card.ts";
import { materials, standard } from "./shapes.ts";
import type { Part, Snapshot } from "./model-output.ts";

function picture(image: Picture) {
  return { width: image.width, height: image.height, data: pixelsAs(image, "rgba8") };
}

function columns(mesh: Mesh) {
  const { mesh: kinds } = about(mesh);
  const names = ["position", "normal", "uv", "color"].filter(key => kinds[key]);
  const data = allOf(mesh, names);
  const get = (key: string) => data[names.indexOf(key)];
  return { position: get("position"), normal: get("normal"), uv: get("uv"), color: get("color") };
}

export function saveModel(value: unknown): WriteJob {
  const parts: Part[] = [], warnings = new Set<string>();
  const pictures = new Map<Picture, ReturnType<typeof picture>>();
  function pixels(image: Picture) {
    const found = pictures.get(image) ?? picture(image);
    pictures.set(image, found);
    return found;
  }
  const share = (value: number | Picture) => typeof value === "number" ? value : pixels(value);
  for (const item of (Array.isArray(value) ? value : [value]) as readonly (Solid | null)[]) {
    if (!item) continue;
    const { geometry, placement, material } = placedOf(item);
    if (!isMesh(geometry)) throw "Use a mesh or objects made of triangles to save this kind of model.";
    if (!about(geometry).vertices) continue;
    const name = "name" in item && typeof item.name === "string" && item.name || "Object " + (parts.length + 1);
    if ("rig" in item && item.rig) warnings.add("Only the current pose is saved.");
    const { tint, alpha, metal, roughness, repeat, image, normalMap, heightMap, shader } = material ?? materials.from();
    if (alpha === "Shadow") warnings.add("Shadow catchers are saved as ordinary surfaces.");
    if (shader && shader.source !== standard.source || heightMap) warnings.add("The plain material replaces surface shaders and height maps.");
    const copies = recipeOf(geometry);
    const data = columns(copies?.base ?? geometry);
    if (!data.uv && (image || normalMap || typeof metal !== "number" || typeof roughness !== "number")) warnings.add("Pictures need UV coordinates.");
    parts.push({
      ...data, name, placement: spaces.solid(placement), instances: copies ? { rows: copies.laid.rows, row } : undefined,
      material: { tint, alpha, repeat, image: image && pixels(image), normalMap: normalMap && pixels(normalMap), metal: share(metal), roughness: share(roughness) },
    });
  }
  if (!parts.length) throw "There are no triangles to save.";
  return { writer: new URL("./model-write.ts", import.meta.url), value: { parts, warnings } satisfies Snapshot };
}
