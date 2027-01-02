import { light } from "@gemma/core/internal.ts";
import { colors, coordinates, png, verticesOf, type Beside, type Part, type Snapshot } from "./model-output.ts";
import { aligned } from "./model-archive.ts";
import type { Pixels } from "./model-plain.ts";

const tuple = (row: ArrayLike<number>) => "(" + Array.from(row).join(", ") + ")";
function list(count: number, value: (index: number) => string | number) {
  return "[" + Array.from({ length: count }, (_, i) => value(i)).join(", ") + "]";
}
const vectors = (data: Float32Array, width: number) => list(data.length / width, i => tuple(data.subarray(width * i, width * i + width)));

function mesh(part: Part, id: number, texture: (image: Pixels) => string) {
  const { position, normal, placement: { x, y, z, origin }, material: { tint, metal, roughness, image, normalMap } } = part;
  const name = part.name.replace(/[^a-zA-Z0-9_]/g, "_"), path = "/Scene/Surface" + id;
  const matrix = [x, y, z, origin.map(n => n / 100)].map((row, k) => tuple([...row, Number(k === 3)])).join(", ");
  const count = verticesOf(part), uv = coordinates(part), rgb = tint.slice(0, 3).map(light.linear);
  const lines = [`    def Mesh "Part${id}_${name}" (`, `        prepend apiSchemas = ["MaterialBindingAPI"]`, `        displayName = ${JSON.stringify(part.name)}`, "    )", "    {",
    "        matrix4d xformOp:transform = (" + matrix + ")", '        uniform token[] xformOpOrder = ["xformOp:transform"]',
    '        uniform token subdivisionScheme = "none"', "        uniform bool doubleSided = true",
    "        int[] faceVertexCounts = " + list(count / 3, () => 3), "        int[] faceVertexIndices = " + list(count, i => i),
    "        point3f[] points = " + vectors(position.map(n => n / 100), 3)];
  function vertex(type: string, values: string) {
    lines.push("        " + type + " = " + values + " (", '            interpolation = "vertex"', "        )");
  }
  if (normal) vertex("normal3f[] normals", vectors(normal, 3));
  if (uv) vertex("texCoord2f[] primvars:st", vectors(uv, 2));
  if (part.color) {
    const color = colors(part, false);
    vertex("color3f[] primvars:displayColor", list(count, i => tuple(color.subarray(4 * i, 4 * i + 3).map(light.linear))));
    vertex("float[] primvars:displayOpacity", list(count, i => color[4 * i + 3]));
  }
  lines.push(`        rel material:binding = <${path}>`, "    }", `    def Material "Surface${id}"`, "    {",
    `        token outputs:surface.connect = <${path}/Preview.outputs:surface>`, '        def Shader "Preview"', "        {",
    '            uniform token info:id = "UsdPreviewSurface"', `            color3f inputs:diffuseColor = ${tuple(rgb)}`,
    "            float inputs:opacity = " + tint[3], "            token outputs:surface");
  const maps: string[] = [];
  function map(type: string, key: string, source: Pixels | number | undefined, channel: string) {
    if (typeof source === "number") lines.push(`            ${type} inputs:${key} = ${source}`);
    else if (source && uv) {
      lines.push(`            ${type} inputs:${key}.connect = <${path}/${key}.outputs:${channel}>`);
      maps.push(`        def Shader "${key}"`, "        {", '            uniform token info:id = "UsdUVTexture"',
        `            asset inputs:file = @${texture(source)}@`, `            float2 inputs:st.connect = <${path}/UV.outputs:result>`,
        `            token inputs:sourceColorSpace = "${key === "diffuseColor" ? "sRGB" : "raw"}"`,
        '            token inputs:wrapS = "repeat"', '            token inputs:wrapT = "repeat"');
      if (key === "diffuseColor") {
        maps.push("            float4 inputs:scale = " + tuple([...rgb, tint[3]]), "            float outputs:a");
        lines.push(`            float inputs:opacity.connect = <${path}/diffuseColor.outputs:a>`);
      }
      if (key === "normal") maps.push("            float4 inputs:scale = (2, 2, 2, 1)", "            float4 inputs:bias = (-1, -1, -1, 0)");
      maps.push(`            ${channel === "r" ? "float" : "float3"} outputs:${channel}`, "        }");
    }
  }
  map("color3f", "diffuseColor", image, "rgb");
  map("float", "metallic", metal, "r");
  map("float", "roughness", roughness, "r");
  map("normal3f", "normal", normalMap, "rgb");
  lines.push("        }", ...maps);
  if (maps.length) lines.push('        def Shader "UV"', "        {", '            uniform token info:id = "UsdPrimvarReader_float2"',
    '            string inputs:varname = "st"', "            float2 outputs:result", "        }");
  lines.push("    }");
  return lines.join("\n");
}

export function writeUsd({ parts, warnings }: Snapshot, beside?: Beside) {
  const files: Record<string, Uint8Array> = {}, images = new Map<Pixels, string>();
  function texture(image: Pixels) {
    const known = images.get(image);
    if (known) return known;
    const bytes = png(image), name = beside ? beside("png", bytes) : "textures/" + images.size + ".png";
    if (!beside) files[name] = bytes;
    images.set(image, name);
    return name;
  }
  if (parts.some(part => part.color)) warnings.add("Some USD viewers show the material instead of vertex colors.");
  const text = ['#usda 1.0', '(', '    defaultPrim = "Scene"', '    metersPerUnit = 1', '    upAxis = "Y"', ')',
    'def Xform "Scene"', '{', ...parts.map((part, i) => mesh(part, i, texture)), '}', ''].join("\n");
  return beside ? text : aligned({ "scene.usda": Buffer.from(text), ...files });
}
