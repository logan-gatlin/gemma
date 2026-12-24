import { existsSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { birefnet } from "./matte-birefnet.js";
import { download, sweep, unpack } from "./matte-files.js";
import { Graph, readHeader } from "./matte-onnx.js";
import { Blend, crop, drawn, matte, overview, tiles, trimap } from "./matte-pixels.js";
import { Model, start, tensor } from "./matte-runtime.js";
import { files, library, megabytes, missing } from "./matte-sources.js";
import { vitmatte } from "./matte-vitmatte.js";

const { platform, arch } = process, machine = `${platform}-${arch}`;
const machines = ["linux-x64", "linux-arm64", "darwin-arm64", "win32-x64", "win32-arm64"];

export const portable = machine === "linux-arm64" || platform === "linux" && (/lvp|swrast/.test(process.env.VK_DRIVER_FILES ?? process.env.VK_ICD_FILENAMES ?? "")
  || !existsSync("/dev/nvidiactl") && !(existsSync("/dev/dri") && readdirSync("/dev/dri").some(name => name.startsWith("renderD"))));

export async function prepare(needed, report) {
  if (!machines.includes(machine)) throw `This node does not work on this kind of computer (${machine})`;
  sweep();
  const absent = missing(needed), total = megabytes(absent);
  let before = 0;
  for (const file of absent) {
    report("Downloading", before, total);
    await download(file, have => report("Downloading", before + have / 1e6, total));
    before += megabytes([file]);
  }
  if (!existsSync(library)) {
    const place = `package/bin/napi-v6/${platform}/${arch}/`;
    unpack(files.runtime.file, name => name.startsWith(place), library);
  }
  rmSync(files.runtime.file, { force: true });
  start(join(library, "onnxruntime_binding.node"));
}

async function open(name, build, size, limit, gpu) {
  const { file } = files[name], header = readHeader(new Uint8Array(await Bun.file(file).slice(0, 1 << 20).arrayBuffer()));
  const graph = new Graph({ ...header, file: file.split(/[\\/]/).at(-1), half: gpu, limit });
  build(graph, size);
  return new Model({ parts: graph.finish(), weights: file, gpu });
}

export async function find(picture, gpu, report) {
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

export async function refine(picture, level, edge, gpu, report) {
  const size = 1024, most = gpu ? 60 : 16;
  let model;
  try {
    for (const first of [true, false]) {
      const map = trimap(level, picture, edge, first), blend = new Blend(picture);
      let list;
      for (let scale = 1; !list || list.length > most; scale *= 2)
        list = [...tiles(map, picture, false, scale * size, scale * 96), ...tiles(map, picture, true, scale * size / 2, scale * 48)];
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
