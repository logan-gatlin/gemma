import { unzip } from "./model-archive.ts";

interface Layer { readonly specsByPath: { "/": { fields: { metersPerUnit?: number } } } }
interface Texture { readonly image?: string; readonly userData?: { readonly scale?: number[] } }
interface Surface { opacity: number; readonly map?: Texture; readonly roughnessMap?: Texture; readonly metalnessMap?: Texture }
interface UV { readonly array: Float32Array }
interface Scene {
  readonly animations: readonly object[];
  traverse(visit: (item: { readonly geometry?: { readonly attributes: { readonly uv?: UV } }; readonly material?: Surface }) => void): void;
}
interface Geometry { setAttribute(key: string, data: object): void }
type Attributes = Record<string, ArrayLike<number> | undefined>;
interface Transform {
  readonly position: object;
  readonly quaternion: { multiply(rotation: object): void };
  readonly scale: { x: number; y: number; z: number };
  readonly matrix: { decompose(position: object, quaternion: object, scale: object): void };
}
interface Composer {
  applyTransform(item: Transform, fields: object, attrs?: object): void;
  _buildGeometry(path: string, attributes: Attributes, skinned: boolean): Geometry;
  readonly imageLoader: { load(uri: string, done: (uri: string) => void): void };
  compose(root: Layer, files: Record<string, string | Layer>, variants: object, base: string): Scene;
}
interface Writer {
  readonly json: { images?: { uri: string }[] };
  processImage(uri: string): number;
  buildMetalRoughTextureAsync(metal?: Texture, rough?: Texture): Promise<Texture | undefined>;
}
interface Exporter {
  register(make: (writer: Writer) => object): void;
  parseAsync(scene: Scene, options: object): Promise<ArrayBuffer>;
}

const load = (file: string) => import("three/addons/" + file + ".js");

export async function readUsd(bytes: Uint8Array, warnings: Set<string>) {
  const [{ USDAParser }, { USDCParser }, { USDComposer }] = await Promise.all([
    load("loaders/usd/USDAParser"), load("loaders/usd/USDCParser"), load("loaders/usd/USDComposer"),
  ]);
  const parser = new USDAParser(), crate = new USDCParser(), decoder = new TextDecoder();
  const files = bytes[0] === 80 && bytes[1] === 75 ? unzip(bytes) : { "scene.usd": bytes };
  const assets: Record<string, Layer | string> = Object.create(null);
  for (const [name, data] of Object.entries(files)) {
    if (/\.usd[ac]?$/i.test(name)) {
      assets[name] = decoder.decode(data.subarray(0, 8)) === "PXR-USDC"
        ? crate.parseData(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength))
        : parser.parseData(decoder.decode(data));
    } else if (/\.(?:png|jpe?g|webp|avif)$/i.test(name)) assets[name] = name;
  }
  const first = Object.keys(files)[0], root = assets[first];
  if (!root || typeof root === "string") throw "This archive has no USD scene";
  const fields = root.specsByPath["/"]?.fields;
  if (fields) fields.metersPerUnit ??= 0.01;
  const composer: Composer = new USDComposer({});
  composer.imageLoader.load = (uri, done) => done(uri);
  const module = "three", { BufferAttribute, Quaternion } = await import(module);
  const transform = composer.applyTransform.bind(composer);
  composer.applyTransform = (item, fields, attrs) => {
    transform(item, fields, attrs);
    const { matrix, position, quaternion, scale } = item;
    if (scale.x < 0 && scale.y < 0 && scale.z < 0 && (Reflect.get(fields, "xformOpOrder") || attrs && Reflect.get(attrs, "xformOpOrder"))) {
      matrix.decompose(position, quaternion, scale);
      quaternion.multiply(new Quaternion(1, 0, 0, 0));
      scale.y *= -1;
      scale.z *= -1;
    }
  };
  const build = composer._buildGeometry.bind(composer);
  composer._buildGeometry = (path, fields, skinned) => {
    const geometry = build(path, fields, skinned);
    const color = fields["primvars:displayColor"], alpha = fields["primvars:displayOpacity"];
    const indices = fields.faceVertexIndices, points = fields.points;
    if (color && color.length > 3 && indices && points) {
      const triangles = fields.faceVertexCounts && Array.from(fields.faceVertexCounts).every(n => n === 3);
      if (triangles && (color.length === points.length || color.length === indices.length * 3)) {
        const attribute = Float32Array.from({ length: indices.length * 4 }, (_, i) => {
          const corner = Math.floor(i / 4), point = color.length === points.length ? indices[corner] : corner;
          return i % 4 === 3 ? alpha?.[point] ?? 1 : color[3 * point + i % 4];
        });
        geometry.setAttribute("color", new BufferAttribute(attribute, 4));
        delete fields["primvars:displayColor"];
      } else warnings.add("Some face colors are reduced to one color");
    }
    return geometry;
  };
  const scene = composer.compose(root, assets, {}, first.slice(0, Math.max(0, first.lastIndexOf("/"))) || ".");
  return portable(scene, warnings, files);
}

export async function readLegacy(bytes: Uint8Array, ending: string, warnings: Set<string>) {
  const module = "three";
  const { Texture, TextureLoader } = await import(module);
  TextureLoader.prototype.load = (uri: string) => new Texture(uri);
  const text = new TextDecoder().decode(bytes);
  if (ending === "dae") {
    const { DOMParser } = await import("@xmldom/xmldom");
    Reflect.set(globalThis, "DOMParser", DOMParser);
    const { ColladaLoader } = await load("loaders/ColladaLoader");
    return portable(new ColladaLoader().parse(text, "").scene, warnings, {});
  }
  const { VRMLLoader } = await load("loaders/VRMLLoader");
  return portable(new VRMLLoader().parse(text, ""), warnings, {});
}

async function portable(scene: Scene, warnings: Set<string>, files: Record<string, Uint8Array>) {
  const { GLTFExporter } = await load("exporters/GLTFExporter");
  const seen = new Set<UV>();
  scene.traverse(({ geometry, material }) => {
    const uv = geometry?.attributes.uv;
    if (uv && !seen.has(uv)) {
      seen.add(uv);
      for (let i = 1; i < uv.array.length; i += 2) uv.array[i] = 1 - uv.array[i];
    }
    const opacity = material?.map?.userData?.scale?.[3];
    if (material && opacity !== undefined && material.opacity === 1) material.opacity = opacity;
    if (material?.metalnessMap || material?.roughnessMap) warnings.add("Separate shine maps are approximated");
  });
  Reflect.set(globalThis, "FileReader", class {
    result?: ArrayBuffer;
    onloadend?(): void;
    async readAsArrayBuffer(blob: Blob) {
      this.result = await blob.arrayBuffer();
      this.onloadend?.();
    }
  });
  const exporter: Exporter = new GLTFExporter();
  exporter.register(writer => {
    writer.processImage = name => {
      const data = Object.hasOwn(files, name) ? files[name] : null;
      const uri = data ? "data:application/octet-stream;base64," + Buffer.from(data).toString("base64") : name;
      return (writer.json.images ??= []).push({ uri }) - 1;
    };
    writer.buildMetalRoughTextureAsync = async (metal, rough) => rough ?? metal;
    return {};
  });
  return new Uint8Array(await exporter.parseAsync(scene, { binary: true, animations: scene.animations }));
}
