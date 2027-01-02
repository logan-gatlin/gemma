import { openGltf, packs } from "./model-sources.ts";
import type { Mesh, Numbers, Vector2, Vector4 } from "@gemma/core";
import { clamp, light, texture } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { allOf } from "./moved.ts";
import { identity, listed, modes, nodeRow, paths, pose, posesOf, roomOf, stood, table, wayOf, type Rig } from "./rig.ts";
import { materials, standard, type Material } from "./shapes.ts";
import { metres, triangles, type Listing } from "./triangles.ts";
import type { Help, Pixels, Solid } from "./model-plain.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Data = Float32Array | Uint32Array;
type Decoder = Awaited<ReturnType<typeof unpacker>>["module"];
type Attributes = Readonly<Record<string, number>>;
type Columns = Readonly<Partial<Record<string, Column>>>;
interface Column { readonly data: Data; readonly width: number }
interface Whole { DecodeArrayToMesh(bytes: Uint8Array, length: number, mesh: object): { ok(): boolean } }
interface Read { readonly index: Data | null; readonly columns: Columns }
interface Slice { readonly buffer: number; readonly byteOffset?: number; readonly byteLength: number }
interface Packed extends Slice { readonly count: number; readonly byteStride: number; readonly mode: string; readonly filter?: string }
interface Packs { readonly EXT_meshopt_compression?: Packed; readonly KHR_meshopt_compression?: Packed }
interface Sparse { readonly count: number; readonly indices: { readonly bufferView: number; readonly byteOffset?: number; readonly componentType: number }; readonly values: { readonly bufferView: number; readonly byteOffset?: number } }
interface Accessor { readonly type: keyof typeof widths; readonly count: number; readonly componentType: number; readonly normalized?: boolean; readonly bufferView?: number; readonly byteOffset?: number; readonly sparse?: Sparse }
interface Shift { readonly offset?: Vector2; readonly scale?: Vector2; readonly rotation?: number; readonly texCoord?: number }
interface Info { readonly index: number; readonly texCoord?: number; readonly extensions?: { readonly KHR_texture_transform?: Shift } }
interface Look {
  readonly name?: string; readonly alphaMode?: string; readonly normalTexture?: Info & { readonly scale?: number };
  readonly pbrMetallicRoughness?: { readonly baseColorFactor?: Numbers; readonly baseColorTexture?: Info; readonly metallicRoughnessTexture?: Info; readonly roughnessFactor?: number; readonly metallicFactor?: number };
  readonly extensions?: { readonly KHR_materials_unlit?: object; readonly KHR_materials_pbrSpecularGlossiness?: { readonly diffuseFactor?: Numbers; readonly diffuseTexture?: Info; readonly glossinessFactor?: number } };
}
interface Primitive {
  readonly attributes: Attributes; readonly indices?: number; readonly mode?: number; readonly material?: number; readonly targets?: readonly Attributes[];
  readonly extensions?: { readonly KHR_draco_mesh_compression?: { readonly bufferView: number; readonly attributes: Attributes } };
}
interface Node {
  readonly extensions?: { readonly EXT_mesh_gpu_instancing?: { readonly attributes: Attributes } };
  readonly name?: string; readonly mesh?: number; readonly skin?: number; readonly children?: readonly number[]; readonly weights?: Numbers;
  readonly translation?: Numbers; readonly rotation?: Numbers; readonly scale?: Numbers; readonly matrix?: Numbers;
}
interface Skin { readonly joints: readonly number[]; readonly inverseBindMatrices?: number }
interface Texture { readonly source?: number; readonly extensions?: { readonly EXT_texture_webp?: { readonly source: number }; readonly EXT_texture_avif?: { readonly source: number }; readonly MSFT_texture_dds?: { readonly source: number }; readonly KHR_texture_basisu?: { readonly source: number } } }
interface Moves {
  readonly name?: string; readonly samplers: readonly { readonly input: number; readonly output: number; readonly interpolation?: string }[];
  readonly channels: readonly { readonly sampler: number; readonly target: { readonly node: number; readonly path: string } }[];
}
export interface Gltf {
  readonly asset?: { readonly version: string }; readonly extensionsRequired?: readonly string[]; readonly extensionsUsed?: readonly string[];
  readonly scene?: number; readonly scenes?: readonly { readonly nodes?: readonly number[] }[]; readonly nodes?: readonly Node[];
  readonly buffers?: readonly { readonly uri?: string; readonly extensions?: Packs }[]; readonly bufferViews?: readonly (Slice & { readonly byteStride?: number; readonly extensions?: Packs })[];
  readonly accessors?: readonly Accessor[]; readonly meshes?: readonly { readonly name?: string; readonly weights?: Numbers; readonly primitives?: readonly Primitive[] }[];
  readonly materials?: readonly Look[]; readonly skins?: readonly Skin[]; readonly textures?: readonly Texture[];
  readonly images?: readonly { readonly uri?: string; readonly bufferView: number }[]; readonly animations?: readonly Moves[];
}
const { max, sqrt } = Math;
const readers: Readonly<Record<number, readonly [read: "getInt8" | "getUint8" | "getInt16" | "getUint16" | "getUint32" | "getFloat32", size: number, top: number]>> = {
  5120: ["getInt8", 1, 127], 5121: ["getUint8", 1, 255], 5122: ["getInt16", 2, 32767], 5123: ["getUint16", 2, 65535],
  5125: ["getUint32", 4, 1], 5126: ["getFloat32", 4, 1],
};
const widths = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
const flat = { ...standard, source: `fn shade(s: Surface) -> vec3f {
  return s.color;
}` };
const damaged = "This file is damaged", names: readonly string[] = Object.keys(paths), widest = Object.values(paths);
const moved = (matrix: Numbers | Data) => [...matrix.slice(0, 12), ...metres([...matrix.slice(12, 15)]), matrix[15]];
const standing = ({ translation, matrix, ...node }: Node) => ({ ...node, ...(translation && { translation: metres(translation) }), ...(matrix && { matrix: moved(matrix) }) });

function placeOf({ texCoord = 0, extensions }: Info) {
  const { offset = [0, 0], scale = [1, 1], rotation = 0, texCoord: set = texCoord } = extensions?.KHR_texture_transform ?? {};
  return { offset, scale, rotation, set };
}
const together = (a: Info, b: Info) => JSON.stringify(placeOf(a)) === JSON.stringify(placeOf(b));

function share({ width, height, data }: Pixels, k: number, factor: number, fits: boolean) {
  const out = new Uint8Array(width * height);
  let sum = 0, same = true;
  for (let i = 0; i < out.length; i++) {
    const n = data[4 * i + k];
    sum += n;
    out[i] = factor * n + 0.5;
    same &&= out[i] === out[0];
  }
  return fits && !same ? fromRecord(texture(), { width, height, data: out }) : factor * sum / out.length / 255;
}

function leaning({ width, height, data }: Pixels, scale: number) {
  if (scale !== 1) for (let i = 0; i < data.length; i += 4) {
    const x = scale * (data[i] - 128), y = scale * (data[i + 1] - 128), z = data[i + 2] - 128, reach = 127 / (sqrt(x * x + y * y + z * z) || 1);
    data[i] = 128.5 + reach * x;
    data[i + 1] = 128.5 + reach * y;
    data[i + 2] = 128.5 + reach * z;
  }
  return fromRecord(texture(), { width, height, data });
}

async function unpacker(json: Gltf) {
  const used = json.extensionsUsed ?? [], meshopt = packs.some(name => used.includes(name)), draco = used.includes("KHR_draco_mesh_compression");
  const [unpacking, module] = await Promise.all([
    meshopt ? import("meshoptimizer/decoder") : undefined,
    draco ? import("draco3dgltf").then(({ default: { createDecoderModule } }) => createDecoderModule({})) : undefined,
  ]);
  await unpacking?.MeshoptDecoder.ready;
  return { MeshoptDecoder: unpacking?.MeshoptDecoder, module };
}

function undraco(module: NonNullable<Decoder>, bytes: Uint8Array, ids: Attributes, wanted: readonly string[]): Read {
  const decoder = new module.Decoder() as InstanceType<typeof module.Decoder> & Whole, mesh = new module.Mesh();
  try {
    if (!decoder.DecodeArrayToMesh(bytes, bytes.length, mesh).ok()) throw damaged;
    const read = <D extends Data>(count: number, Type: { new(buffer: ArrayBufferLike, at: number, count: number): D; readonly BYTES_PER_ELEMENT: number }, heap: "HEAPU32" | "HEAPF32", fill: (size: number, at: number) => void) => {
      const size = count * Type.BYTES_PER_ELEMENT, at = module._malloc(size);
      fill(size, at);
      const out = new Type(module[heap].buffer, at, count).slice();
      module._free(at);
      return out;
    };
    const index = read(3 * mesh.num_faces(), Uint32Array, "HEAPU32", (size, at) => decoder.GetTrianglesUInt32Array(mesh, size, at));
    const columns: Record<string, Column> = {};
    for (const [name, id] of Object.entries(ids)) if (wanted.includes(name)) {
      const attribute = decoder.GetAttributeByUniqueId(mesh, id), width = attribute.num_components();
      columns[name] = { width, data: read(width * mesh.num_points(), Float32Array, "HEAPF32", (size, at) =>
        decoder.GetAttributeDataArrayForAllPoints(mesh, attribute, module.DT_FLOAT32, size, at)) };
    }
    return { index, columns };
  } finally {
    module.destroy(mesh);
    module.destroy(decoder);
  }
}

function corners(mode: number, index: Data | null, count: number) {
  if (mode === 4) return index;
  const out = new Uint32Array(3 * max(0, count - 2)), at = (i: number) => index ? index[i] : i;
  for (let i = 0; i < count - 2; i++)
    out.set(mode === 6 ? [at(i + 1), at(i + 2), at(0)] : i % 2 ? [at(i + 1), at(i), at(i + 2)] : [at(i), at(i + 1), at(i + 2)], 3 * i);
  return out;
}

export async function readGltf(bytes: Uint8Array, { fetch, lacks, picture, pixels }: Help, screenColors = false): Promise<Solid[]> {
  const display = (n: number) => screenColors ? clamp(n) : light.display(clamp(n));
  const { json, rest, missing } = openGltf(bytes), { nodes: original = [], meshes = [], accessors = [], bufferViews = [], materials: looksInFile = [], skins = [], textures = [], images = [], animations = [] } = json;
  if (original.length > 100_000) throw "This model has too many parts";
  const nodes = [...original];
  if (missing) lacks.add(`Showing the model without ${missing}`);
  if (json.extensionsUsed?.some(name => name === "VRM" || name.startsWith("VRMC_"))) lacks.add("Avatar expressions and spring physics are left out");
  let budget = 512 * 1024 * 1024;
  function reserve(size: number) {
    if (!Number.isSafeInteger(size) || size < 0) throw damaged;
    if ((budget -= size) < 0) throw "The unpacked model is too large";
  }
  const { MeshoptDecoder, module } = await unpacker(json);
  const buffers = await Promise.all((json.buffers ?? []).map(({ uri, extensions }, i) =>
    uri ? fetch(uri) : packs.some(name => extensions?.[name]) ? null : i ? Promise.reject(damaged) : rest));

  const slice = ({ buffer, byteOffset = 0, byteLength }: Slice) => {
    const data = buffers[buffer];
    if (!data || byteOffset + byteLength > data.length) throw damaged;
    return data.subarray(byteOffset, byteOffset + byteLength);
  };
  const views: Uint8Array[] = [];
  function viewAt(i: number) {
    if (views[i]) return views[i];
    const view = bufferViews[i], pack = packs.map(name => view?.extensions?.[name]).find(found => !!found);
    if (!view) throw damaged;
    if (!pack) return views[i] = slice(view);
    reserve(pack.count * pack.byteStride);
    const out = new Uint8Array(pack.count * pack.byteStride);
    MeshoptDecoder?.decodeGltfBuffer(out, pack.count, pack.byteStride, slice(pack), pack.mode, pack.filter);
    return views[i] = out;
  }
  function numbers(count: number, width: number, kind: number, normalized: boolean, bytes: Uint8Array, offset: number, stride?: number): Data {
    const [read, size, top] = readers[kind], step = stride || size * width, end = offset + (count - 1) * step + size * width;
    if (count && end > bytes.length) throw damaged;
    const out = new (kind === 5125 ? Uint32Array : Float32Array)(count * width), view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    for (let i = 0, to = 0; i < count; i++) for (let k = 0; k < width; k++) {
      const n = view[read](offset + i * step + k * size, true);
      out[to++] = normalized ? max(-1, n / top) : n;
    }
    return out;
  }
  const columns: Column[] = [];
  function column(i: number): Column {
    if (columns[i]) return columns[i];
    const { type, count, componentType, normalized = false, bufferView, byteOffset = 0, sparse } = accessors[i] ?? {}, width = widths[type];
    if (!width || !readers[componentType]) throw damaged;
    reserve(count * width * 4);
    const data = bufferView === undefined ? new Float32Array(count * width)
      : numbers(count, width, componentType, normalized, viewAt(bufferView), byteOffset, bufferViews[bufferView].byteStride);
    if (sparse) {
      const { count: few, indices, values } = sparse;
      if (!Number.isSafeInteger(few) || few < 0 || few > count) throw damaged;
      reserve(4 * few * (width + 1));
      const places = numbers(few, 1, indices.componentType, false, viewAt(indices.bufferView), indices.byteOffset ?? 0);
      const changed = numbers(few, width, componentType, normalized, viewAt(values.bufferView), values.byteOffset ?? 0);
      places.forEach((place, k) => data.set(changed.subarray(k * width, (k + 1) * width), place * width));
    }
    return columns[i] = { data, width };
  }

  function read({ attributes, indices, mode = 4, extensions }: Primitive): Read {
    const names = ["POSITION", "NORMAL", "COLOR_0", "TEXCOORD_0", "TEXCOORD_1", "JOINTS_0", "WEIGHTS_0", "JOINTS_1", "WEIGHTS_1"], pack = extensions?.KHR_draco_mesh_compression;
    if (pack && module) return undraco(module, viewAt(pack.bufferView), pack.attributes, names);
    const found = Object.fromEntries(names.filter(name => name in attributes).map(name => [name, column(attributes[name])]));
    const index = indices === undefined ? null : column(indices).data;
    const count = index?.length ?? found.POSITION.data.length / 3;
    if (mode !== 4) reserve(12 * count);
    return { index: corners(mode, index, count), columns: found };
  }

  const imageOf = (info?: Info) => {
    const texture = info && textures[info.index] as Texture | undefined;
    return texture?.extensions?.EXT_texture_webp?.source ?? texture?.source ?? texture?.extensions?.EXT_texture_avif?.source ?? texture?.extensions?.MSFT_texture_dds?.source ?? texture?.extensions?.KHR_texture_basisu?.source;
  };
  const files: Promise<Uint8Array>[] = [];
  function fileOf(i: number) {
    const { uri, bufferView } = images[i] ?? {};
    return files[i] ??= uri ? fetch(uri) : Promise.resolve(viewAt(bufferView));
  }
  const looks: Record<number, ReturnType<typeof lookOf>> = {};
  async function lookOf(i?: number): Promise<{ readonly art: Info | undefined; readonly material: Material }> {
    const { pbrMetallicRoughness: base = {}, normalTexture: bumps, extensions = {}, alphaMode = "OPAQUE" } = (i === undefined ? undefined : looksInFile[i]) ?? {}, old = extensions.KHR_materials_pbrSpecularGlossiness;
    const [r, g, b, a] = (old ? old.diffuseFactor : base.baseColorFactor) ?? [1, 1, 1, 1], color = old ? old.diffuseTexture : base.baseColorTexture;
    const dull = old ? undefined : base.metallicRoughnessTexture, plain = !!extensions.KHR_materials_unlit, art = color ?? (plain ? undefined : bumps ?? dull), solid = alphaMode === "OPAQUE";
    const [source, mixed, purple] = [color, dull, bumps].map(imageOf), roughness = clamp(base.roughnessFactor ?? 1), metal = clamp(base.metallicFactor ?? 1), strength = bumps?.scale ?? 1;
    const [fits, leans] = [dull, bumps].map(info => !!art && !!info && together(art, info));
    if (!plain && bumps && !leans) lacks.add("Bumps on other UVs are left out");
    if (!plain && dull && !fits) lacks.add("Shine on other UVs is only an average");
    const [image, shares, normalMap] = await Promise.all([
      source === undefined ? null : picture(source + " " + solid, () => fileOf(source), solid),
      plain || mixed === undefined ? null : pixels([mixed, roughness, metal, fits].join(), () => fileOf(mixed), pixels => [share(pixels, 1, roughness, fits), share(pixels, 2, metal, fits)] as const),
      plain || !leans || purple === undefined ? null : pixels([purple, strength].join(), () => fileOf(purple), pixels => leaning(pixels, strength)),
    ]);
    const tint: Vector4 = [...three(k => display([r, g, b][k])), solid ? 1 : a];
    return {
      art, material: materials.from({
        tint, alpha: alphaMode === "BLEND" ? "Blend" : "Cutout", ...(image && { image }), ...(art && { repeat: [1, 1] }),
        ...(plain ? { shader: flat } : {
          roughness: old ? 1 - (old.glossinessFactor ?? 1) : shares?.[0] ?? roughness,
          metal: old ? 0 : shares?.[1] ?? metal,
          ...(normalMap && { normalMap }),
        }),
      }),
    };
  }

  const shape = ({ columns, index }: Read, art?: Info, point?: Listing) => {
    const { POSITION, NORMAL, COLOR_0 } = columns, { offset: [ox, oy], scale: [sx, sy], rotation, set } = placeOf(art ?? { index: 0 });
    if (!POSITION) return null;
    reserve(48 * (index?.length ?? POSITION.data.length / 3));
    const [c, s] = [Math.cos(rotation), Math.sin(rotation)], uv = columns["TEXCOORD_" + set] ?? (art && { data: new Float32Array(POSITION.data.length / 3 * 2), width: 2 });
    const turned = Float32Array.from(uv?.data ?? []);
    if (uv) for (let i = 0; i < turned.length; i += 2) {
      const u = sx * uv.data[i], v = sy * uv.data[i + 1];
      turned[i] = c * u + s * v + ox;
      turned[i + 1] = 1 - (c * v - s * u + oy);
    }
    return triangles(index ? index.length : POSITION.data.length / 3, {
      position: { ...POSITION, index }, normal: NORMAL && { ...NORMAL, index }, uv: uv && { data: turned, width: 2, index },
      color: COLOR_0 && { data: COLOR_0.data.map((n, i) => i % COLOR_0.width === 3 ? n : display(n)), width: COLOR_0.width, index }, point,
    });
  };

  for (const [i, node] of original.entries()) {
    const instances = node.extensions?.EXT_mesh_gpu_instancing;
    if (!instances || node.mesh === undefined) continue;
    const lists = Object.entries(instances.attributes).map(([key, id]) => ({ key, ...column(id) }));
    const count = lists[0]?.data.length / lists[0]?.width;
    if (!(count > 0) || !lists.every(({ data, width }) => data.length === width * count)) throw damaged;
    if (nodes.length + count > 100_000) throw "This model has too many copies";
    const field = (key: string, width: number) => {
      const source = lists.find(list => list.key === key);
      if (source && source.width !== width) throw damaged;
      return (at: number) => source && Array.from(source.data.subarray(at * width, at * width + width));
    };
    const translation = field("TRANSLATION", 3), rotation = field("ROTATION", 4), scale = field("SCALE", 3);
    const children = [...node.children ?? []];
    nodes[i] = { ...node, mesh: undefined, children };
    for (let j = 0; j < count; j++) children.push(nodes.push({
      mesh: node.mesh, name: node.name, translation: translation(j), rotation: rotation(j), scale: scale(j),
    }) - 1);
  }
  const child = new Set(nodes.flatMap(node => node.children ?? []));
  const order: (readonly [node: number, parent: number])[] = [], seen = new Set<number>();
  (function walk(list, parent) {
    for (const i of list) {
      if (!nodes[i] || seen.has(i)) throw damaged;
      seen.add(i);
      order.push([i, parent]);
      walk(nodes[i].children ?? [], i);
    }
  })(json.scenes?.[json.scene ?? 0]?.nodes ?? nodes.map((_, i) => i).filter(i => !child.has(i)), -1);
  const spot = new Map(order.map(([i], at) => [i, at])), spotOf = (i: number) => spot.get(i) ?? -1;

  const clips: { readonly name: string; readonly seconds: number }[] = [], pool: Data[] = [];
  const tracks: { readonly animation: number; readonly node: number; readonly path: number; readonly mode: number; readonly count: number; readonly width: number; readonly times: number; readonly values: number }[] = [];
  let filled = 0;
  function keep(data: Data) {
    reserve(data.byteLength);
    pool.push(data);
    return (filled += data.length) - data.length;
  }
  for (const [i, { name, channels, samplers }] of animations.entries()) {
    let seconds = 0;
    for (const { sampler, target } of channels) {
      const { input, output, interpolation = "LINEAR" } = samplers[sampler] ?? {}, path = names.indexOf(target.path), mode = modes.indexOf(interpolation);
      if (!spot.has(target.node) || path < 0) continue;
      const times = column(input).data, values = column(output).data, count = times.length, width = widest[path] || values.length / count / (mode === 2 ? 3 : 1);
      if (mode < 0 || !count || !Number.isInteger(width) || values.length < count * width * (mode === 2 ? 3 : 1)) throw damaged;
      if (!times.every(Number.isFinite) || !values.every(Number.isFinite)) {
        lacks.add("Some animation keys are damaged and have been left out");
        continue;
      }
      tracks.push({ animation: clips.length, node: spotOf(target.node), path, mode, count, width, times: keep(times), values: keep(path ? values : metres(values)) });
      seconds = max(seconds, times[times.length - 1]);
    }
    if (tracks.at(-1)?.animation !== clips.length) continue;
    const plain = name?.trim() || "Animation " + (i + 1);
    let own = plain;
    for (let n = 2; clips.some(clip => clip.name === own); n++) own = plain + " " + n;
    clips.push({ name: own, seconds });
  }
  const all = new Float32Array(filled);
  pool.reduce((at, data) => (all.set(data, at), at + data.length), 0);
  const file = { nodes: listed("nodes", order.map(([i, parent]) => nodeRow(spotOf(parent), standing(nodes[i])))), tracks: listed("tracks", tracks), numbers: table("numbers", all.length, { value: all }) };
  if (clips.length * nodes.length > 150_000) throw "There is too much animation in this model";
  const stance = pose(file, -1, 0), poses = clips.map(({ seconds }, i) => posesOf(file, i, seconds));
  const moving = new Set<number>(), swelling = new Set(tracks.filter(({ path }) => path === 3).map(({ node }) => node));
  const pushed = new Set(tracks.filter(({ path }) => path < 3).map(({ node }) => node));
  order.forEach(([, parent], at) => { if (pushed.has(at) || moving.has(spotOf(parent))) moving.add(at); });

  function bodyOf({ columns, index }: Read, targets: readonly Attributes[] | false | undefined, skin: number | undefined, art: Info | undefined) {
    const { POSITION, NORMAL } = columns;
    if (!POSITION) return null;
    const width = POSITION.data.length / 3, own = index ?? Uint32Array.from({ length: width }, (_, i) => i), count = NORMAL ? width : own.length;
    const at = NORMAL ? (i: number) => i : (i: number) => own[i], picked = (data: Data, width: number) => NORMAL ? data : Float32Array.from({ length: width * count }, (_, i) => data[width * own[i / width | 0] + i % width]);
    const geometry = shape({ columns, index }, art, { data: Float32Array.from({ length: count }, (_, i) => i), width: 1, index: NORMAL ? own : undefined });
    if (!geometry) return null;
    const normal = new Float32Array(3 * count), [sides, corners] = allOf(geometry, ["normal", "point"]);
    corners.forEach((point, i) => normal.set(sides.subarray(3 * i, 3 * i + 3), 3 * point));
    const points = table("body", count, { position: metres(picked(POSITION.data, 3)), normal }), body: { skin?: Rig["skin"]; bones?: Rig["bones"]; targets?: Rig["targets"] } = {};
    if (skin !== undefined) {
      const sets = [0, 1].flatMap(n => {
        const joints = columns["JOINTS_" + n], weights = columns["WEIGHTS_" + n];
        return joints && weights ? [[joints.data, weights.data] as const] : [];
      });
      const { length } = skins[skin].joints, wide = 4 * max(1, sets.length);
      reserve(16 * wide * count);
      const joint = new Float64Array(wide * count), weight = new Float64Array(wide * count);
      for (let i = 0; i < count; i++) {
        const held = sets.flatMap(([joints, weights]) => [0, 1, 2, 3].map((k): Vector2 => [joints[4 * at(i) + k], weights[4 * at(i) + k]])).filter(([joint, weight]) => weight > 0 && joint < length);
        const total = held.reduce((sum, [, weight]) => sum + weight, 0);
        if (!total) held.push([length, 1]);
        held.forEach(([bone, share], k) => { joint[wide * i + k] = bone, weight[wide * i + k] = share / (total || 1); });
      }
      body.skin = table("skin", wide * count, { joint, weight });
      body.bones = bonesOf(skin);
    }
    if (targets) {
      reserve(24 * count * targets.length);
      const moves = Object.fromEntries(["position", "normal"].map(name => [name, new Float32Array(3 * count * targets.length)]));
      targets.forEach((target, i) => ["position", "normal"].forEach(name => {
        const from = target[name.toUpperCase()];
        if (from === undefined) return;
        const move = picked(column(from).data, 3);
        moves[name].set(name === "position" ? metres(move) : move, 3 * count * i);
      }));
      body.targets = table("body", count * targets.length, moves);
    }
    return { geometry, body: { points, ...body } };
  }

  const boneTables: NonNullable<Rig["bones"]>[] = [];
  const bonesOf = (i: number) => boneTables[i] ??= (({ joints, inverseBindMatrices }: Skin) => {
    const back = inverseBindMatrices === undefined ? null : column(inverseBindMatrices).data;
    return listed("bones", [...joints.map((joint, i) => ({ node: spotOf(joint), way: back ? wayOf(moved(back.subarray(16 * i, 16 * i + 16))) : identity })), { node: -1, way: identity }]);
  })(skins[i]);

  const shapes = new Map<string, Mesh | null>(), parts: Solid[] = [];
  for (const [i] of order) {
    const { mesh, skin, name, weights } = nodes[i], { primitives = [], name: own, weights: common } = (mesh === undefined ? undefined : meshes[mesh]) ?? {};
    const solids = primitives.filter(({ mode = 4 }) => mode > 3), bones = skin === undefined ? undefined : skins[skin], node = spotOf(i), swells = swelling.has(node);
    for (const [k, primitive] of solids.entries()) {
      if (parts.length >= 100_000) throw "This model has too many parts";
      const { art, material } = await (looks[primitive.material ?? -1] ??= lookOf(primitive.material)), { targets } = primitive;
      const stands = targets?.map((_, i) => (weights ?? common)?.[i] ?? 0), shifts = targets && (swells || stands?.some(share => !!share)), bends = bones || shifts;
      const key = [mesh, primitives.indexOf(primitive)].join(), made: ReturnType<typeof bodyOf> | { readonly geometry: Mesh | null; readonly body?: undefined } = bends ? bodyOf(read(primitive), shifts && targets, bones ? skin : undefined, art) : { geometry: shapes.get(key) ?? shape(read(primitive), art) };
      if (!made?.geometry) continue;
      if (!bends) shapes.set(key, made.geometry);
      const still = { geometry: made.geometry, rig: { ...file, node, ...made.body, ...(shifts && { weights: stands }) } };
      const moves = swells && targets || (bones ? bones.joints.some(joint => moving.has(spotOf(joint))) : moving.has(node));
      parts.push({
        name: (name ?? own ?? "Part " + (parts.length + 1)) + (solids.length > 1 ? ", " + (looksInFile[primitive.material ?? -1]?.name ?? k + 1) : ""),
        ...await stood(still, stance), material,
        ...(moves && { rig: { ...still.rig, animations: clips.map((clip, i) => ({ ...clip, box: roomOf(still, poses[i]) })) } }),
      });
    }
  }
  if (missing && !parts.length) throw `This file needs ${missing}, which Gemma does not read`;
  return parts;
}
