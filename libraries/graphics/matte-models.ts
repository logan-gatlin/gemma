import { existsSync, readFileSync, readdirSync } from "node:fs";
import { birefnet } from "./matte-birefnet.ts";
import { print, recall, remember } from "./matte-files.ts";
import { Blend, crop, drawn, flatten, matte, overview, tiles, trimap, type Image, type Tile } from "./matte-pixels.ts";
import { files, listed } from "./matte-sources.ts";
import { vitmatte } from "./matte-vitmatte.ts";
import { turn, type Report } from "./onnx-files.ts";
import { Graph, readHeader } from "./onnx-graph.ts";
import { Model, install, start, sweep, tensor } from "./onnx-runtime.ts";
import { basename } from "node:path";

export interface Job { readonly picture: Image; readonly rough: Uint8Array | null; readonly edge: number; readonly gpu: boolean }
type Named = Parameters<typeof listed>[0];

const { platform, arch } = process;

const gigabyte = 2 ** 30;
const maker = () => print(Buffer.concat(["birefnet", "models", "pixels", "sources", "vitmatte"].map(name => readFileSync(new URL(`./matte-${name}.ts`, import.meta.url)))), 0).slice(0, 8);

const portable = platform === "linux" && (arch === "arm64" || /lvp|swrast/.test(process.env.VK_DRIVER_FILES ?? process.env.VK_ICD_FILENAMES ?? "")
  || !existsSync("/dev/nvidiactl") && !(existsSync("/dev/dri") && readdirSync("/dev/dri").some(name => name.startsWith("renderD"))));

function roomFor(bytes: number) {
  if (platform !== "linux") return;
  const free = 1024 * Number(/MemAvailable:\s+(\d+)/.exec(readFileSync("/proc/meminfo", "latin1"))?.[1]);
  if (free < bytes) throw `This needs ${bytes / gigabyte} GB of free memory, and ${(free / gigabyte).toFixed(1)} GB are left. Close other programs and try again.`;
}

async function prepare(needed: Named, report: Report) {
  sweep();
  await install(listed(needed), report);
  start();
}

async function open(name: Named[number], build: (graph: Graph, size: number) => void, size: number, limit: number, gpu: boolean) {
  const { file } = files[name], header = readHeader(new Uint8Array(await Bun.file(file).slice(0, 1 << 20).arrayBuffer()));
  const graph = new Graph({ ...header, file: basename(file), half: gpu, limit });
  build(graph, size);
  return new Model({ parts: graph.finish(), weights: file, gpu });
}

async function find(picture: Image, gpu: boolean, report: Report) {
  const size = 2048;
  report("Finding the subject");
  const model = await open("subject", birefnet, size, 600, gpu), steps = model.parts.length;
  try {
    const alpha = await model.run({ image: tensor(overview(picture, size), 1, 3, size, size) }, step => report("Finding the subject", step, steps));
    return matte(alpha, size, picture);
  } finally {
    model.close();
  }
}

async function refine(picture: Image, level: Uint8Array, edge: number, gpu: boolean, report: Report) {
  const size = 1024, most = gpu ? 60 : 16;
  let model: Model | undefined;
  try {
    for (const first of [true, false]) {
      const map = trimap(level, picture, edge, first), blend = new Blend(picture);
      let list: Tile[], scale = 1;
      do {
        list = [...tiles(map, picture, false, scale * size, scale * 96), ...tiles(map, picture, true, scale * size / 2, scale * 48)];
        scale *= 2;
      } while (list.length > most);
      if (!list.length) return level;
      report("Refining the edges", 0, list.length);
      model ??= await open("edges", vitmatte, size, Infinity, gpu);
      for (const [n, tile] of list.entries()) {
        report("Refining the edges", n, list.length);
        blend.add(await model.run({ image: tensor(crop(picture, map, tile, size), 1, 4, size, size) }), size, tile);
      }
      level = blend.finish(map, level);
      if (!map.includes(drawn)) break;
    }
    return level;
  } finally {
    model?.close();
  }
}

export async function separate({ picture, rough, edge, gpu }: Job, report: Report) {
  const { width, height } = picture, area = width * height, image = { width, height, data: flatten(picture) };
  let release = null as (() => void) | null;
  const ready = async (needed: Named, bytes: number) => {
    if (!gpu) roomFor(bytes);
    release ??= await turn(() => report("Waiting its turn"));
    await prepare(needed, report);
    if (gpu && portable) throw { retry: true, reason: "There is no graphics card" };
  };
  const seen = `${maker()}-${print(picture.data, width)}`;
  let level = rough ?? recall(seen, area);
  if (!level) {
    await ready(edge ? ["subject", "edges"] : ["subject"], 6.5 * gigabyte);
    level = await find(image, gpu, report);
    remember(seen, level);
  }
  if (edge) {
    const name = [seen, print(level, width), edge].join("-");
    let fine = recall(name, area);
    if (!fine) {
      await ready(["edges"], 3 * gigabyte);
      fine = await refine(image, level, edge, gpu, report);
      remember(name, fine);
    }
    level = fine;
  }
  release?.();
  return level;
}
