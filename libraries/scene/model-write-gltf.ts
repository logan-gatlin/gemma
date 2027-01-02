import type { Transform } from "@gemma/core";
import { clamp, light, vectors } from "@gemma/core/internal.ts";
import { colors, coordinates, png, type Beside, type Part, type Snapshot } from "./model-output.ts";
import type { Pixels } from "./model-plain.ts";

const instancing = "EXT_mesh_gpu_instancing";
export const matrix = ({ x, y, z, origin }: Transform<3>) => [...x, 0, ...y, 0, ...z, 0, ...origin.map(n => n / 100), 1];

function packed(rough: number | Pixels, metal: number | Pixels) {
  if (typeof rough === "number" && typeof metal === "number") return;
  const maps = [rough, metal].filter((n): n is Pixels => typeof n !== "number");
  const width = Math.max(...maps.map(m => m.width)), height = Math.max(...maps.map(m => m.height));
  if (width * height > 64e6) throw "The shine maps are too large to combine.";
  const data = new Uint8Array(width * height * 4).fill(255);
  function put(input: Pixels | number, channel: number) {
    if (typeof input === "number") return;
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const i = Math.floor(y * input.height / height) * input.width + Math.floor(x * input.width / width);
      data[4 * (y * width + x) + channel] = input.data[4 * i];
    }
  }
  put(rough, 1);
  put(metal, 2);
  return { data, width, height };
}

export class Binary {
  private length = 0;
  private readonly blocks: Uint8Array[] = [];
  readonly bufferViews: object[] = [];
  readonly accessors: object[] = [];
  view(bytes: Uint8Array, target?: number) {
    const byteOffset = this.length, byteLength = bytes.byteLength;
    this.blocks.push(bytes);
    this.length += byteLength;
    const pad = (4 - byteLength % 4) % 4;
    if (pad) this.blocks.push(new Uint8Array(pad)), this.length += pad;
    return this.bufferViews.push({ buffer: 0, byteOffset, byteLength, target }) - 1;
  }
  column(data: Float32Array | Uint32Array, width: number, bounds = false, target: number | undefined = 34962) {
    if (!data.every(Number.isFinite)) throw "A model coordinate is not finite.";
    const bufferView = this.view(new Uint8Array(data.buffer, data.byteOffset, data.byteLength), target || undefined);
    const min = Array<number>(width).fill(Infinity), max = min.map(() => -Infinity);
    if (bounds) for (let i = 0; i < data.length; i++) {
      min[i % width] = Math.min(min[i % width], data[i]);
      max[i % width] = Math.max(max[i % width], data[i]);
    }
    const type = width === 16 ? "MAT4" : width === 1 ? "SCALAR" : "VEC" + width;
    return this.accessors.push({ bufferView, componentType: data instanceof Uint32Array ? 5125 : 5126, count: data.length / width, type, ...bounds && { min, max } }) - 1;
  }
  finish(scene: object, beside?: Beside) {
    const binary = Buffer.concat(this.blocks, this.length);
    const json = JSON.stringify({
      asset: { version: "2.0", generator: "Gemma" }, ...scene, accessors: this.accessors, bufferViews: this.bufferViews,
      buffers: [{ byteLength: binary.length, uri: beside?.("bin", binary) }],
    });
    return beside ? Buffer.from(json) : glb(json, binary);
  }
}

export function glb(json: string, binary: Uint8Array) {
  const text = Buffer.from(json), size = Math.ceil(text.length / 4) * 4, length = 28 + size + binary.length;
  const header = Buffer.alloc(28 + size, 32);
  header.write("glTF");
  header.writeUInt32LE(2, 4);
  header.writeUInt32LE(length, 8);
  header.writeUInt32LE(size, 12);
  header.write("JSON", 16);
  header.set(text, 20);
  header.writeUInt32LE(binary.length, 20 + size);
  header.writeUInt32LE(0x004e4942, 24 + size);
  return Buffer.concat([header, binary]);
}

function decompose({ x, y, z, origin }: Transform<3>) {
  const { cross, dot, times } = vectors;
  const scale = [Math.hypot(...x), Math.hypot(...y), Math.hypot(...z)];
  if (dot(x, cross(y, z)) < 0) scale[0] *= -1;
  if (scale.includes(0)) return;
  const u = times(x, 1 / scale[0]), v = times(y, 1 / scale[1]), w = times(z, 1 / scale[2]);
  if ([dot(u, v), dot(v, w), dot(u, w)].some(n => Math.abs(n) > 1e-5)) return;
  const basis = [u, v, w], trace = u[0] + v[1] + w[2];
  const i = [0, 1, 2].reduce((a, b) => basis[a][a] > basis[b][b] ? a : b), j = (i + 1) % 3, k = (i + 2) % 3;
  const rotation = [0, 0, 0, 0];
  if (trace > 0) {
    const t = 2 * Math.sqrt(1 + trace);
    rotation.splice(0, 4, (v[2] - w[1]) / t, (w[0] - u[2]) / t, (u[1] - v[0]) / t, t / 4);
  } else {
    const t = 2 * Math.sqrt(1 + 2 * basis[i][i] - trace);
    rotation[i] = t / 4;
    rotation[j] = (basis[i][j] + basis[j][i]) / t;
    rotation[k] = (basis[i][k] + basis[k][i]) / t;
    rotation[3] = (basis[j][k] - basis[k][j]) / t;
  }
  return { translation: origin.map(n => n / 100), rotation, scale };
}

function copiesOf({ row, rows }: NonNullable<Part["instances"]>, binary: Binary, plain: boolean) {
  const count = rows.length / row, translation = new Float32Array(3 * count), rotation = new Float32Array(4 * count), scale = new Float32Array(3 * count);
  const read = (at: number) => [rows[at], rows[at + 1], rows[at + 2]] as const;
  const copy = (at: number) => ({ x: read(at), y: read(at + 4), z: read(at + 8), origin: read(at + 12) });
  for (let i = 0; i < count; i++) {
    const trs = decompose(copy(i * row));
    if (plain || !trs) return { children: Array.from({ length: count }, (_, i) => matrix(copy(i * row))) };
    translation.set(trs.translation, 3 * i);
    rotation.set(trs.rotation, 4 * i);
    scale.set(trs.scale, 3 * i);
  }
  return { extensions: { [instancing]: { attributes: {
    TRANSLATION: binary.column(translation, 3, true), ROTATION: binary.column(rotation, 4), SCALE: binary.column(scale, 3),
  } } } };
}

export function writeGltf({ parts, warnings }: Snapshot, beside?: Beside, screenColors = false) {
  const channel = (n: number, i: number) => screenColors || i % 4 === 3 ? clamp(n) : light.linear(clamp(n));
  const binary = new Binary(), meshes: object[] = [], nodes: object[] = [], images: object[] = [], materials: object[] = [], roots: number[] = [];
  const maps = new Map<Pixels, number>();
  const count = parts.reduce((n, { instances }) => n + (instances ? instances.rows.length / instances.row : 0), parts.length);
  if (count > 100_000) throw "Save fewer objects and copies in one model.";
  let instanced = false;
  function texture(image?: Pixels) {
    if (!image) return;
    const known = maps.get(image);
    if (known !== undefined) return { index: known };
    const bytes = png(image), index = images.push(beside ? { uri: beside("png", bytes) } : { mimeType: "image/png", bufferView: binary.view(bytes) }) - 1;
    maps.set(image, index);
    return { index };
  }
  for (const part of parts) {
    const { position, normal, name, material: { tint, alpha, roughness, metal, image, normalMap }, instances, placement } = part;
    const uv = coordinates(part), color = part.color && colors(part, false).map(channel);
    const attributes = {
      POSITION: binary.column(position.map(n => n / 100), 3, true), NORMAL: normal && binary.column(normal, 3),
      TEXCOORD_0: uv && binary.column(uv.map((n, i) => i % 2 ? 1 - n : n), 2), COLOR_0: color && binary.column(color, 4),
    };
    const material = materials.push({
      name, alphaMode: alpha === "Blend" || tint[3] < 1 || color?.some((n, i) => i % 4 === 3 && n < 1) ? "BLEND" : image ? "MASK" : "OPAQUE",
      normalTexture: uv && texture(normalMap), doubleSided: true,
      pbrMetallicRoughness: {
        baseColorFactor: tint.map(channel), baseColorTexture: uv && texture(image), metallicRoughnessTexture: uv && texture(packed(roughness, metal)),
        metallicFactor: typeof metal === "number" ? clamp(metal) : 1, roughnessFactor: typeof roughness === "number" ? clamp(roughness) : 1,
      },
    }) - 1;
    const mesh = meshes.push({ name, primitives: [{ attributes, material }] }) - 1;
    const copies = instances && copiesOf(instances, binary, !!beside);
    const children = copies?.children?.map(matrix => nodes.push({ name, mesh, matrix }) - 1);
    if (copies?.extensions) instanced = true;
    const transform = decompose(placement);
    if (!transform) warnings.add("Some programs cannot display a skewed transform.");
    roots.push(nodes.push({ name, ...transform ?? { matrix: matrix(placement) }, ...children ? { children } : { mesh, extensions: copies?.extensions } }) - 1);
  }
  if (instanced) warnings.add("Programs without GPU instancing show one copy. GLTF keeps every copy in those programs.");
  return binary.finish({
    scene: 0, scenes: [{ nodes: roots }], nodes, meshes, materials, ...images.length && { images, textures: images.map((_, source) => ({ source })) },
    ...instanced && { extensionsUsed: [instancing] },
  }, beside);
}
