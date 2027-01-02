import { Binary } from "./model-write-gltf.ts";

interface Module {
  memory: WebAssembly.Memory;
  _initialize(): void;
  allocate(size: number): number;
  load(at: number, size: number): number;
}
interface Node {
  readonly name: string; readonly children: number[]; readonly translation: number[]; readonly rotation: number[]; readonly scale: number[];
  mesh?: number; skin?: number;
}
interface Primitive { readonly attributes: Record<string, number>; readonly material?: number; targets?: object[] }
interface Mesh { readonly primitives: Primitive[]; weights?: number[] }
interface Clip { readonly name: string; readonly channels: object[]; readonly samplers: object[] }
interface Look { readonly alphaMode: string; readonly pbrMetallicRoughness: { readonly baseColorFactor: number[]; baseColorTexture?: object }; normalTexture?: object }
const names = ["POSITION", "NORMAL", "TEXCOORD_0", "COLOR_0", "JOINTS_0", "WEIGHTS_0", "JOINTS_1", "WEIGHTS_1"];

export async function readFbx(bytes: Uint8Array) {
  const code = await Bun.file(new URL("./model-fbx.wasm", import.meta.url)).bytes();
  const binary = new Binary(), nodes: Node[] = [], roots: number[] = [], meshes: Mesh[] = [], skins: object[] = [], materials: Look[] = [], images: object[] = [], animations: Clip[] = [];
  const decoder = new TextDecoder();
  let wasm: Module, total = 0;
  const array = (at: number, count: number) => {
    if ((total += count * 4) > 384 * 1024 * 1024) throw "This FBX model is too large";
    return new Float32Array(wasm.memory.buffer, at, count).slice();
  };
  const view = (at: number, count: number) => new Uint8Array(wasm.memory.buffer, at, count);
  const text = (at: number, count: number) => decoder.decode(view(at, count));
  let bones: number[] = [], back: number[] = [];
  const { instance } = await WebAssembly.instantiate(code, {
    wasi_snapshot_preview1: { random_get(at: number, length: number) { crypto.getRandomValues(view(at, length)); return 0; } },
    env: {
      object(parent: number, at: number, length: number, transform: number) {
        const way = [...array(transform, 10)];
        (parent < 0 ? roots : nodes[parent].children).push(nodes.length);
        nodes.push({ name: text(at, length), children: [], translation: way.slice(0, 3), rotation: way.slice(3, 7), scale: way.slice(7) });
        bones = [];
        back = [];
      },
      joint(id: number, at: number) {
        bones.push(id);
        const matrix = array(at, 12);
        for (let i = 0; i < 12; i += 3) back.push(matrix[i], matrix[i + 1], matrix[i + 2], Number(i === 9));
      },
      part(material: number) {
        const node = nodes.at(-1)!;
        node.mesh ??= meshes.push({ primitives: [] }) - 1;
        if (bones.length) node.skin ??= skins.push({ joints: bones, inverseBindMatrices: binary.column(Float32Array.from(back), 16) }) - 1;
        meshes[node.mesh].primitives.push({ attributes: {}, material: material < 0 ? undefined : material });
      },
      attribute(kind: number, at: number, count: number, weight: number) {
        const mesh = meshes.at(-1)!, primitive = mesh.primitives.at(-1)!, values = array(at, count);
        if (kind === 8) {
          (primitive.targets ??= []).push({ POSITION: binary.column(values, 3) });
          if (mesh.primitives.length === 1) (mesh.weights ??= []).push(weight);
        } else {
          if (kind === 2) for (let i = 1; i < values.length; i += 2) values[i] = 1 - values[i];
          primitive.attributes[names[kind]] = binary.column(values, kind < 2 ? 3 : kind === 2 ? 2 : 4);
        }
      },
      surface(at: number) {
        const [r, g, b, a, roughnessFactor, metallicFactor] = array(at, 6);
        const pbrMetallicRoughness = { baseColorFactor: [r, g, b, a], roughnessFactor, metallicFactor };
        materials.push({ pbrMetallicRoughness, alphaMode: a < 1 ? "BLEND" : "MASK" });
      },
      image(normal: number, name: number, length: number, at: number, count: number) {
        const uri = text(name, length).replaceAll("\\", "/");
        if (!count && !uri) return;
        const index = images.push(count ? { bufferView: binary.view(view(at, count).slice()) } : { uri }) - 1;
        const material = materials.at(-1)!;
        if (normal) material.normalTexture = { index };
        else material.pbrMetallicRoughness.baseColorTexture = { index };
      },
      clip(at: number, length: number) {
        animations.push({ name: text(at, length), channels: [], samplers: [] });
      },
      track(node: number, kind: number, count: number, width: number, times: number, values: number) {
        const clip = animations.at(-1)!, path = ["translation", "rotation", "scale", "weights"][kind];
        const input = binary.column(array(times, count), 1), output = binary.column(array(values, count * width), kind === 3 ? 1 : width);
        clip.channels.push({ target: { node, path }, sampler: clip.samplers.push({ input, output }) - 1 });
      },
    },
  });
  wasm = instance.exports as unknown as Module;
  wasm._initialize();
  const at = wasm.allocate(bytes.length);
  view(at, bytes.length).set(bytes);
  if (!wasm.load(at, bytes.length)) throw "This FBX file is damaged or too large";
  return binary.finish({ scenes: [{ nodes: roots }], nodes, meshes, skins, materials, images, textures: images.map((_, source) => ({ source })), animations });
}
