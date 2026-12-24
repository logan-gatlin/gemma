import { createMesh, light, readBuffer, vector } from "@gemma/core";
import { identity, modes, nodeRow, numbersOf, paths, pose, posesOf, roomOf, stood, table, wayOf } from "./rig.js";
import { standard } from "./shapes.js";
import { metres, triangles } from "./triangles.js";

const { max, min } = Math;
const readers = {
  5120: ["getInt8", 1, 127], 5121: ["getUint8", 1, 255], 5122: ["getInt16", 2, 32767], 5123: ["getUint16", 2, 65535],
  5125: ["getUint32", 4, 1], 5126: ["getFloat32", 4, 1],
};
const widths = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
const packs = ["EXT_meshopt_compression", "KHR_meshopt_compression"];
const known = new Set([...packs, "KHR_draco_mesh_compression", "KHR_mesh_quantization", "KHR_texture_transform", "EXT_texture_webp", "KHR_texture_basisu",
  "KHR_lights_punctual", "KHR_materials_variants", "KHR_xmp_json_ld", "KHR_animation_pointer", "KHR_node_visibility"]);
const flat = { ...standard, source: `fn shade(s: Surface) -> vec3f {
  return s.color;
}` };
const damaged = "This file is damaged";
const moved = matrix => [...matrix.slice(0, 12), ...metres(matrix.slice(12, 15)), matrix[15]];
const standing = ({ translation, matrix, ...node }) => ({ ...node, ...(translation && { translation: metres(translation) }), ...(matrix && { matrix: moved(matrix) }) });

function open(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), parts = {};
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
  let json;
  try { json = JSON.parse(new TextDecoder().decode(text)); } catch { throw damaged; }
  if (!json?.asset) throw "This is not a glTF file";
  if (!String(json.asset.version).startsWith("2")) throw "This is an old glTF file. Gemma reads version 2";
  const missing = json.extensionsRequired?.find(name => !known.has(name) && !name.startsWith("KHR_materials_"));
  if (missing) throw `This file needs ${missing}, which Gemma does not read`;
  return { json, rest: parts[0x004e4942] };
}

async function unpacker(json) {
  const used = json.extensionsUsed ?? [], meshopt = packs.some(name => used.includes(name)), draco = used.includes("KHR_draco_mesh_compression");
  const [{ MeshoptDecoder } = {}, module] = await Promise.all([
    meshopt ? import("meshoptimizer/decoder") : undefined,
    draco ? import("draco3dgltf").then(({ default: { createDecoderModule } }) => createDecoderModule({})) : undefined,
  ]);
  await MeshoptDecoder?.ready;
  return { MeshoptDecoder, module };
}

function undraco(module, bytes, ids, wanted) {
  const decoder = new module.Decoder(), mesh = new module.Mesh();
  try {
    if (!decoder.DecodeArrayToMesh(bytes, bytes.length, mesh).ok()) throw damaged;
    const read = (count, Type, heap, fill) => {
      const size = count * Type.BYTES_PER_ELEMENT, at = module._malloc(size);
      fill(size, at);
      const out = new Type(module[heap].buffer, at, count).slice();
      module._free(at);
      return out;
    };
    const index = read(3 * mesh.num_faces(), Uint32Array, "HEAPU32", (size, at) => decoder.GetTrianglesUInt32Array(mesh, size, at));
    const columns = {};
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

function corners(mode, index, count) {
  if (mode === 4) return index;
  const out = new Uint32Array(3 * max(0, count - 2)), at = i => index ? index[i] : i;
  for (let i = 0; i < count - 2; i++)
    out.set(mode === 6 ? [at(i + 1), at(i + 2), at(0)] : i % 2 ? [at(i + 1), at(i), at(i + 2)] : [at(i), at(i + 1), at(i + 2)], 3 * i);
  return out;
}

export async function readGltf(bytes, { fetch, picture, average }) {
  const { json, rest } = open(bytes), { nodes = [], meshes = [], accessors = [], bufferViews = [], materials = [], skins = [], textures = [], images = [], animations = [] } = json;
  const { MeshoptDecoder, module } = await unpacker(json);
  const buffers = await Promise.all((json.buffers ?? []).map(({ uri, extensions }, i) =>
    uri ? fetch(uri) : packs.some(name => extensions?.[name]) ? null : i ? Promise.reject(damaged) : rest));

  const slice = ({ buffer, byteOffset = 0, byteLength }) => {
    const data = buffers[buffer];
    if (!data || byteOffset + byteLength > data.length) throw damaged;
    return data.subarray(byteOffset, byteOffset + byteLength);
  };
  const views = [];
  function viewAt(i) {
    if (views[i]) return views[i];
    const view = bufferViews[i], pack = packs.map(name => view?.extensions?.[name]).find(Boolean);
    if (!view) throw damaged;
    if (!pack) return views[i] = slice(view);
    const out = new Uint8Array(pack.count * pack.byteStride);
    MeshoptDecoder.decodeGltfBuffer(out, pack.count, pack.byteStride, slice(pack), pack.mode, pack.filter);
    return views[i] = out;
  }
  function numbers(count, width, kind, normalized, bytes, offset, stride) {
    const [read, size, top] = readers[kind], step = stride || size * width, end = offset + (count - 1) * step + size * width;
    if (count && end > bytes.length) throw damaged;
    const out = new (kind === 5125 ? Uint32Array : Float32Array)(count * width), view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    for (let i = 0, to = 0; i < count; i++) for (let k = 0; k < width; k++) {
      const n = view[read](offset + i * step + k * size, true);
      out[to++] = normalized ? max(-1, n / top) : n;
    }
    return out;
  }
  const columns = [];
  function column(i) {
    if (columns[i]) return columns[i];
    const { type, count, componentType, normalized, bufferView, byteOffset = 0, sparse } = accessors[i] ?? {}, width = widths[type];
    if (!width || !readers[componentType]) throw damaged;
    const data = bufferView === undefined ? new Float32Array(count * width)
      : numbers(count, width, componentType, normalized, viewAt(bufferView), byteOffset, bufferViews[bufferView].byteStride);
    if (sparse) {
      const { count: few, indices, values } = sparse;
      const places = numbers(few, 1, indices.componentType, false, viewAt(indices.bufferView), indices.byteOffset ?? 0);
      const changed = numbers(few, width, componentType, normalized, viewAt(values.bufferView), values.byteOffset ?? 0);
      places.forEach((place, k) => data.set(changed.subarray(k * width, (k + 1) * width), place * width));
    }
    return columns[i] = { data, width };
  }

  function read({ attributes, indices, mode = 4, extensions }) {
    const names = ["POSITION", "NORMAL", "COLOR_0", "TEXCOORD_0", "TEXCOORD_1", "JOINTS_0", "WEIGHTS_0", "JOINTS_1", "WEIGHTS_1"], pack = extensions?.KHR_draco_mesh_compression;
    if (pack) return undraco(module, viewAt(pack.bufferView), pack.attributes, names);
    const found = Object.fromEntries(names.filter(name => name in attributes).map(name => [name, column(attributes[name])]));
    const index = indices === undefined ? null : column(indices).data;
    return { index: corners(mode, index, index?.length ?? found.POSITION.data.length / 3), columns: found };
  }

  const imageOf = info => textures[info?.index]?.extensions?.EXT_texture_webp?.source ?? textures[info?.index]?.source ?? textures[info?.index]?.extensions?.KHR_texture_basisu?.source;
  const files = [];
  function fileOf(i) {
    const { uri, bufferView } = images[i] ?? {};
    return files[i] ??= uri ? fetch(uri) : Promise.resolve(viewAt(bufferView));
  }
  const looks = [];
  async function lookOf(i) {
    const { pbrMetallicRoughness: base = {}, extensions = {}, alphaMode = "OPAQUE" } = materials[i] ?? {}, old = extensions.KHR_materials_pbrSpecularGlossiness;
    const [r, g, b, a] = (old ? old.diffuseFactor : base.baseColorFactor) ?? [1, 1, 1, 1], art = old ? old.diffuseTexture : base.baseColorTexture;
    const source = imageOf(art), rough = imageOf(base.metallicRoughnessTexture), solid = alphaMode === "OPAQUE";
    const [image, shares] = await Promise.all([
      source === undefined ? null : picture(source + " " + solid, () => fileOf(source), solid),
      old || rough === undefined ? null : average(rough, () => fileOf(rough)),
    ]);
    const tint = [...[r, g, b].map(n => light.display(max(0, min(1, n)))), solid ? 1 : a];
    return {
      art, material: {
        tint, alpha: alphaMode === "BLEND" ? "Blend" : "Cutout", ...(image && { image, repeat: true }),
        ...(extensions.KHR_materials_unlit ? { shader: flat } : {
          roughness: old ? 1 - (old.glossinessFactor ?? 1) : (base.roughnessFactor ?? 1) * (shares?.[1] ?? 1),
          metal: old ? 0 : (base.metallicFactor ?? 1) * (shares?.[2] ?? 1),
        }),
      },
    };
  }

  const shape = ({ columns, index }, art, point) => {
    const { POSITION, NORMAL, COLOR_0 } = columns, change = art?.extensions?.KHR_texture_transform ?? {}, uv = columns["TEXCOORD_" + (change.texCoord ?? art?.texCoord ?? 0)];
    if (!POSITION) return null;
    const [ox, oy] = change.offset ?? [0, 0], [sx, sy] = change.scale ?? [1, 1], [c, s] = [Math.cos(change.rotation ?? 0), Math.sin(change.rotation ?? 0)];
    const turned = uv && Float32Array.from(uv.data);
    if (uv) for (let i = 0; i < turned.length; i += 2) {
      const u = sx * uv.data[i], v = sy * uv.data[i + 1];
      turned[i] = c * u + s * v + ox;
      turned[i + 1] = 1 - (c * v - s * u + oy);
    }
    const on = column => column && { ...column, index };
    return triangles(index ? index.length : POSITION.data.length / 3, {
      position: on(POSITION), normal: on(NORMAL), uv: uv && { data: turned, width: 2, index },
      color: COLOR_0 && { data: COLOR_0.data.map((n, i) => i % COLOR_0.width === 3 ? n : light.display(max(0, min(1, n)))), width: COLOR_0.width, index }, point,
    });
  };

  const order = [], seen = new Set();
  (function walk(list, parent) {
    for (const i of list) {
      if (!nodes[i] || seen.has(i)) throw damaged;
      seen.add(i);
      order.push([i, parent]);
      walk(nodes[i].children ?? [], i);
    }
  })(json.scenes?.[json.scene ?? 0]?.nodes ?? nodes.map((_, i) => i).filter(i => !nodes.some(({ children }) => children?.includes(i))), -1);
  const spot = new Map(order.map(([i], at) => [i, at])), spotOf = i => spot.get(i) ?? -1;

  const clips = [], tracks = [], pool = [];
  let filled = 0;
  function keep(data) {
    pool.push(data);
    return (filled += data.length) - data.length;
  }
  for (const [i, { name, channels, samplers }] of animations.entries()) {
    let seconds = 0;
    for (const { sampler, target } of channels) {
      const { input, output, interpolation = "LINEAR" } = samplers[sampler] ?? {}, path = Object.keys(paths).indexOf(target.path), mode = modes.indexOf(interpolation);
      if (!spot.has(target.node) || path < 0) continue;
      const times = column(input).data, values = column(output).data, count = times.length, width = paths[target.path] || values.length / count / (mode === 2 ? 3 : 1);
      if (mode < 0 || !count || !Number.isInteger(width) || values.length < count * width * (mode === 2 ? 3 : 1)) throw damaged;
      tracks.push({ animation: clips.length, node: spotOf(target.node), path, mode, count, width, times: keep(times), values: keep(path ? values : metres(values)) });
      seconds = max(seconds, times.at(-1));
    }
    if (tracks.at(-1)?.animation !== clips.length) continue;
    const plain = name?.trim() || "Animation " + (i + 1);
    let own = plain;
    for (let n = 2; clips.some(clip => clip.name === own); n++) own = plain + " " + n;
    clips.push({ name: own, seconds });
  }
  const all = new Float32Array(filled);
  pool.reduce((at, data) => (all.set(data, at), at + data.length), 0);
  const file = { nodes: table("nodes", order.map(([i, parent]) => nodeRow(spotOf(parent), standing(nodes[i])))), tracks: table("tracks", tracks), numbers: numbersOf(all) };
  const stance = pose(file, -1, 0), poses = clips.map(({ seconds }, i) => posesOf(file, i, seconds));
  const moving = new Set(), swelling = new Set(tracks.filter(({ path }) => path === 3).map(({ node }) => node));
  const pushed = new Set(tracks.filter(({ path }) => path < 3).map(({ node }) => node));
  order.forEach(([, parent], at) => { if (pushed.has(at) || moving.has(spotOf(parent))) moving.add(at); });

  function bodyOf({ columns, index }, targets, skin, art) {
    const { POSITION, NORMAL } = columns;
    if (!POSITION) return null;
    const width = POSITION.data.length / 3, own = index ?? Uint32Array.from({ length: width }, (_, i) => i), count = NORMAL ? width : own.length;
    const at = NORMAL ? i => i : i => own[i], picked = (data, width) => NORMAL ? data : Float32Array.from({ length: width * count }, (_, i) => data[width * own[i / width | 0] + i % width]);
    const geometry = shape({ columns, index }, art, { data: Float32Array.from({ length: count }, (_, i) => i), width: 1, index: NORMAL ? own : undefined });
    if (!geometry) return null;
    const normal = new Float32Array(3 * count), sides = readBuffer(geometry, "normal"), attributes = { position: vector(3), normal: vector(3) };
    readBuffer(geometry, "point").forEach((point, i) => normal.set(sides.subarray(3 * i, 3 * i + 3), 3 * point));
    const given = { position: metres(picked(POSITION.data, 3)), normal }, body = {};
    if (skin !== undefined) {
      const sets = [0, 1].filter(n => columns["JOINTS_" + n] && columns["WEIGHTS_" + n]).map(n => [columns["JOINTS_" + n].data, columns["WEIGHTS_" + n].data]);
      const { length } = skins[skin].joints, wide = 4 * max(1, sets.length), joints = given.joints = new Float32Array(wide * count), weights = given.weights = new Float32Array(wide * count);
      attributes.joints = attributes.weights = vector(wide);
      for (let i = 0; i < count; i++) {
        const held = sets.flatMap(([joint, weight]) => [0, 1, 2, 3].map(k => [joint[4 * at(i) + k], weight[4 * at(i) + k]])).filter(([joint, weight]) => weight > 0 && joint < length);
        const total = held.reduce((sum, [, weight]) => sum + weight, 0);
        if (!total) held.push([length, 1]);
        held.forEach(([joint, weight], k) => { joints[wide * i + k] = joint, weights[wide * i + k] = weight / (total || 1); });
      }
      body.bones = bonesOf(skin);
    }
    if (targets) {
      const moves = Object.fromEntries(["position", "normal"].map(name => [name, new Float32Array(3 * count * targets.length)]));
      targets.forEach((target, i) => ["position", "normal"].forEach(name => {
        const from = target[name.toUpperCase()];
        if (from === undefined) return;
        const move = picked(column(from).data, 3);
        moves[name].set(name === "position" ? metres(move) : move, 3 * count * i);
      }));
      body.targets = createMesh({ position: vector(3), normal: vector(3) }, moves);
    }
    return { geometry, body: { points: createMesh(attributes, given), ...body } };
  }

  const boneTables = [];
  const bonesOf = i => boneTables[i] ??= (({ joints, inverseBindMatrices }) => {
    const back = inverseBindMatrices === undefined ? null : column(inverseBindMatrices).data;
    return table("bones", [...joints.map((joint, i) => ({ node: spotOf(joint), way: back ? wayOf(moved(back.subarray(16 * i, 16 * i + 16))) : identity })), { node: -1, way: identity }]);
  })(skins[i]);

  const shapes = new Map(), parts = [];
  for (const [i] of order) {
    const { mesh, skin, name, weights } = nodes[i], { primitives = [], name: own, weights: common } = meshes[mesh] ?? {};
    const solids = primitives.filter(({ mode = 4 }) => mode > 3), bones = skins[skin], node = spotOf(i), swells = swelling.has(node);
    for (const [k, primitive] of solids.entries()) {
      const { art, material } = await (looks[primitive.material ?? -1] ??= lookOf(primitive.material)), { targets } = primitive;
      const stands = targets?.map((_, i) => (weights ?? common)?.[i] ?? 0), shifts = targets && (swells || stands.some(Boolean)), bends = bones || shifts;
      const key = [mesh, primitives.indexOf(primitive)].join(), made = bends ? bodyOf(read(primitive), shifts && targets, bones ? skin : undefined, art) : { geometry: shapes.get(key) ?? shape(read(primitive), art) };
      if (!made?.geometry) continue;
      if (!bends) shapes.set(key, made.geometry);
      const still = { geometry: made.geometry, rig: { ...file, node, ...made.body, ...(shifts && { weights: stands }) } };
      const moves = swells && targets || (bones ? bones.joints.some(joint => moving.has(spotOf(joint))) : moving.has(node));
      parts.push({
        name: (name ?? own ?? "Part " + (parts.length + 1)) + (solids.length > 1 ? ", " + (materials[primitive.material]?.name ?? k + 1) : ""),
        ...stood(still, stance), material,
        ...(moves && { rig: { ...still.rig, animations: clips.map((clip, i) => ({ ...clip, box: roomOf(still, poses[i]) })) } }),
      });
    }
  }
  return parts;
}
