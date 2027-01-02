import { posix } from "node:path";
import { zipSync } from "fflate";
import { XMLParser } from "fast-xml-parser";
import { light } from "@gemma/core/internal.ts";
import { unzip } from "./model-archive.ts";
import { byte, inPlace, painted, textured, verticesOf, type Snapshot } from "./model-output.ts";
import { Binary } from "./model-write-gltf.ts";

const xml = (name: string) => name.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const header = '<?xml version="1.0" encoding="UTF-8"?>';
const core = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const color = "http://schemas.microsoft.com/3dmanufacturing/material/2015/02";
const amfColor = ([r, g, b, a]: Iterable<number>) => `<color><r>${r}</r><g>${g}</g><b>${b}</b><a>${a}</a></color>`;

export function printModel({ parts, warnings }: Snapshot, amf: boolean) {
  const resources: string[] = [], items: string[] = [];
  if (parts.some(part => part.uv || textured(part) || part.material.roughness !== 1 || part.material.metal !== 0))
    warnings.add("The print keeps colors but leaves out textures, UVs and shine.");
  const colored = amf && parts.some(painted);
  for (const [i, part] of parts.entries()) {
    const placed = inPlace(part), position = placed.position, rgba = placed.color(), name = xml(part.name), id = 2 * i + 1;
    const points = new Map<string, number>(), colors = new Map<string, number>(), vertices: string[] = [], faces: string[] = [];
    const paint = colored || painted(part), indices: number[] = [], properties: number[] = [];
    for (let j = 0; j < verticesOf(part); j++) {
      const x = position[3 * j] * 10, y = -position[3 * j + 2] * 10, z = position[3 * j + 1] * 10;
      const [r, g, b, a] = rgba.subarray(j * 4, j * 4 + 4);
      const hex = "#" + [r, g, b, a].map(n => byte(n).toString(16).padStart(2, "0")).join("").toUpperCase();
      const key = [x, y, z, amf ? hex : ""].join();
      if (!points.has(key)) {
        points.set(key, points.size);
        const tint = amf && part.color ? amfColor([r, g, b, a]) : "";
        vertices.push(amf ? `<vertex><coordinates><x>${x}</x><y>${y}</y><z>${z}</z></coordinates>${tint}</vertex>` : `<vertex x="${x}" y="${y}" z="${z}"/>`);
      }
      if (!colors.has(hex)) colors.set(hex, colors.size);
      indices[j % 3] = points.get(key)!;
      properties[j % 3] = colors.get(hex)!;
      if (j % 3 === 2) {
        const [u, v, w] = indices;
        const tint = paint ? ` pid="${id + 1}" p1="${properties[0]}" p2="${properties[1]}" p3="${properties[2]}"` : "";
        faces.push(amf ? `<triangle><v1>${u}</v1><v2>${v}</v2><v3>${w}</v3></triangle>` : `<triangle v1="${u}" v2="${v}" v3="${w}"${tint}/>`);
      }
    }
    if (paint && !amf) resources.push(`<m:colorgroup id="${id + 1}">`, Array.from(colors.keys(), hex => `<m:color color="${hex}"/>`).join(""), "</m:colorgroup>");
    const group = amf ? "volume" : "triangles";
    const tint = amf && paint && !part.color ? amfColor(part.material.tint) : "";
    const propertiesOf = paint ? ` pid="${id + 1}" pindex="0"` : "";
    resources.push(amf ? `<object id="${id}"><metadata type="name">${name}</metadata>${tint}` : `<object id="${id}" type="model" name="${name}"${propertiesOf}>`,
      "<mesh><vertices>", vertices.join(""), `</vertices><${group}>`, faces.join(""), `</${group}></mesh></object>`);
    items.push(`<item objectid="${id}"/>`);
  }
  if (amf) return header + '<amf unit="millimeter" version="1.1">' + resources.join("") + "</amf>";
  const model = header + `<model unit="millimeter" xml:lang="en-US" xmlns="${core}" xmlns:m="${color}"><resources>` +
    resources.join("") + "</resources><build>" + items.join("") + "</build></model>";
  const types = header + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>';
  const rels = header + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>';
  return zipSync({ "[Content_Types].xml": Buffer.from(types), "_rels/.rels": Buffer.from(rels), "3D/3dmodel.model": Buffer.from(model) }, { level: 3 });
}

interface Item { readonly objectid: string; readonly transform?: string; readonly path?: string }
interface Face { readonly v1: string; readonly v2: string; readonly v3: string; readonly pid?: string; readonly p1?: string; readonly p2?: string; readonly p3?: string }
interface Object3d {
  readonly id: string; readonly name?: string; readonly pid?: string; readonly pindex?: string;
  readonly mesh?: { readonly vertices: { readonly vertex: { readonly x: string; readonly y: string; readonly z: string }[] }; readonly triangles: { readonly triangle: Face[] } };
  readonly components?: { readonly component: Item[] };
}
interface Resources {
  readonly object: Object3d[];
  readonly colorgroup?: { readonly id: string; readonly color: { readonly color: string }[] }[];
  readonly basematerials?: { readonly id: string; readonly base: { readonly displaycolor: string }[] }[];
}
interface Model { readonly resources: Resources; readonly unit?: string; readonly build: { readonly item: Item[] } }
const units: Record<string, number> = { micron: 1e-6, millimeter: 0.001, centimeter: 0.01, inch: 0.0254, foot: 0.3048, meter: 1 };
const list = new Set(["object", "vertex", "triangle", "component", "item", "colorgroup", "color", "basematerials", "base"]);
const parser = new XMLParser({ removeNSPrefix: true, ignoreAttributes: false, attributeNamePrefix: "", isArray: (name, _path, _leaf, attribute) => !attribute && list.has(name) });
const damaged = "This 3MF file is damaged";

export function readPrint(bytes: Uint8Array, warnings: Set<string>) {
  const files = unzip(bytes), name = Object.keys(files).find(name => /^3d\/3dmodel\.model$/i.test(name)) ?? Object.keys(files).find(name => /\.model$/i.test(name));
  if (!name) throw damaged;
  const layers = new Map<string, ReturnType<typeof layer>>();
  let remaining = 96 * 1024 * 1024;
  function layer(path: string) {
    if (!files[path]) throw "Missing 3MF part " + path;
    if ((remaining -= files[path].length) < 0) throw "The unpacked 3MF model is too large";
    const text = new TextDecoder().decode(files[path]);
    if (/<!DOCTYPE|<!ENTITY/i.test(text)) throw "XML declarations with entities are not supported";
    const { resources, build, unit = "millimeter" }: Model = parser.parse(text).model;
    const scale = units[unit], objects = new Map(resources.object.map(obj => [obj.id, obj]));
    if (!Number.isFinite(scale)) throw "Unknown 3MF units";
    const palettes = new Map<string, string[]>();
    for (const group of resources.colorgroup ?? []) palettes.set(group.id, group.color.map(c => c.color));
    for (const group of resources.basematerials ?? []) palettes.set(group.id, group.base.map(c => c.displaycolor));
    return { path, objects, palettes, scale, build };
  }
  const main = layer(name);
  layers.set(name, main);
  const binary = new Binary(), nodes: object[] = [], meshes: object[] = [], known = new Map<Object3d, number>();
  function shape(object: Object3d, palettes: Map<string, string[]>) {
    const { mesh, pid, pindex } = object;
    if (!mesh) return;
    if (known.has(object)) return known.get(object);
    const points = mesh.vertices.vertex, faces = mesh.triangles.triangle;
    const positions = new Float32Array(9 * faces.length), colors = new Float32Array(12 * faces.length).fill(1);
    let painted = false, corner = 0;
    for (const face of faces) {
      const property = face.pid ?? pid, palette = property && palettes.get(property);
      if (property && !palette) warnings.add("Some print materials are left out");
      const keys = [face.p1, face.p2, face.p3];
      for (const key of [face.v1, face.v2, face.v3]) {
        const { x, y, z } = points[Number(key)];
        positions.set([Number(x), Number(y), Number(z)], 3 * corner);
        if (palette) {
          const hex = palette[Number(keys[corner % 3] ?? face.p1 ?? pindex ?? 0)];
          if (!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(hex)) throw damaged;
          for (let k = 0; k < 4; k++) {
            const n = parseInt(hex.slice(1 + k * 2, 3 + k * 2) || "ff", 16);
            colors[4 * corner + k] = k === 3 ? n / 255 : light.bytes[n];
          }
          painted = true;
        }
        corner++;
      }
    }
    const attributes = { POSITION: binary.column(positions, 3), COLOR_0: painted ? binary.column(colors, 4) : undefined };
    const index = meshes.push({ primitives: [{ attributes, material: 0 }] }) - 1;
    known.set(object, index);
    return index;
  }
  function add({ objectid, transform, path }: Item, parent: typeof main, depth: number): number {
    if (depth > 64 || nodes.length >= 100_000) throw "This 3MF assembly has too many parts";
    let current = parent;
    if (path) {
      const file = posix.join(path.startsWith("/") ? "" : posix.dirname(parent.path), decodeURIComponent(path).replace(/^\//, ""));
      current = layers.get(file) ?? layer(file);
      layers.set(file, current);
    }
    const object = current.objects.get(objectid);
    if (!object) throw damaged;
    const t = transform?.trim().split(/\s+/).map(Number);
    if (t && (t.length !== 12 || !t.every(Number.isFinite))) throw damaged;
    const ratio = current.scale / parent.scale;
    const matrix = t?.map((n, i) => i < 9 ? n * ratio : n).flatMap((n, i) => i % 3 === 2 ? [n, Number(i === 11)] : [n]);
    const scale = !matrix && ratio !== 1 ? [ratio, ratio, ratio] : undefined;
    const children = object.components?.component.map(item => add(item, current, depth + 1));
    return nodes.push({ name: object.name ?? "Part " + objectid, matrix, scale, mesh: shape(object, current.palettes), children }) - 1;
  }
  const { build, scale } = main;
  const children = build.item.map(item => add(item, main, 0));
  const root = nodes.push({ rotation: [-Math.SQRT1_2, 0, 0, Math.SQRT1_2], scale: [scale, scale, scale], children }) - 1;
  return binary.finish({ nodes, meshes, scenes: [{ nodes: [root] }], materials: [{ pbrMetallicRoughness: { metallicFactor: 0 } }] });
}
