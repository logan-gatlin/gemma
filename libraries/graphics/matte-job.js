import { readFileSync, writeFileSync } from "node:fs";
import { setPriority } from "node:os";
import { pathToFileURL } from "node:url";
import { note, print, recall, remember, turn } from "./matte-files.js";
import { cutout, flatten, tidy } from "./matte-pixels.js";

const gigabyte = 2 ** 30;
const maker = () => print(Buffer.concat(["birefnet", "models", "pixels", "sources", "vitmatte"].map(name => readFileSync(new URL(`./matte-${name}.js`, import.meta.url)))), 0).slice(0, 8);

function yielding() {
  try {
    setPriority(10);
    if (process.platform === "linux") writeFileSync("/proc/self/oom_score_adj", "800");
  } catch {}
}

function roomFor(bytes) {
  if (process.platform !== "linux") return;
  const free = 1024 * /MemAvailable:\s+(\d+)/.exec(readFileSync("/proc/meminfo", "latin1"))?.[1];
  if (free < bytes) throw `This needs ${bytes / gigabyte} GB of free memory, and ${(free / gigabyte).toFixed(1)} GB are left. Close other programs and try again`;
}

async function work({ status, picture, rough, edge, standin, gpu }) {
  let last = -Infinity;
  const report = (stage, done, total) => {
    const now = performance.now();
    if (done && done < total && now - last < 100) return;
    last = now;
    note(status, { stage, done, total });
  };
  const load = standin ? () => null : recall, save = standin ? () => {} : remember;
  let release, models;
  const ready = async (needed, bytes) => {
    if (standin) return models ??= await import(pathToFileURL(standin).href);
    models ??= await import("./matte-models.js");
    if (!gpu) roomFor(bytes);
    release ??= await turn(() => report("Waiting its turn"));
    await models.prepare(needed, report);
    if (gpu && models.portable) throw { retry: true, reason: "There is no graphics card" };
    return models;
  };
  const { width, height } = picture, area = width * height, image = { width, height, data: flatten(picture) };
  const seen = `${maker()}-${print(picture.data, width)}`;
  let level = rough ?? load(seen, area);
  if (!level) {
    level = await (await ready(edge ? ["subject", "edges"] : ["subject"], 6.5 * gigabyte)).find(image, gpu, report);
    save(seen, level);
  }
  if (edge) {
    const name = [seen, print(level, width), edge].join("-");
    let fine = load(name, area);
    if (!fine) {
      fine = await (await ready(["edges"], 3 * gigabyte)).refine(image, level, edge, gpu, report);
      save(name, fine);
    }
    level = fine;
  }
  release?.();
  report("Cleaning the colors");
  return cutout(picture, tidy(level));
}

process.on("disconnect", () => process.exit());
process.once("message", async job => {
  yielding();
  let reply;
  try {
    reply = { result: await work(job) };
  } catch (error) {
    reply = typeof error === "string" ? { error } : { retry: true, error: String(error.reason ?? error.message ?? error) };
  }
  process.send(reply, () => process.exit());
});
