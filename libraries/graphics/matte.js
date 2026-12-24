import { readdirSync, readFileSync, rmSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createTexture, readBuffer } from "@gemma/core";
import { folder, make, note, print } from "./matte-files.js";
import { missing } from "./matte-sources.js";
import { coverage } from "./pixels.js";

const pixels = image => ({ ...image.texture, data: readBuffer(image) });
const crowded = /out of (device |host )?memory|OUT_OF_\w*MEMORY|allocat|insufficient|Invalid Buffer/i;
const exhausted = "There is not enough free memory for this picture. Close other programs and try again";

const known = new WeakMap();
function statusName(image, masked, { edge, start }) {
  if (!known.has(image)) known.set(image, print(readBuffer(image), image.texture.width));
  return known.get(image) + "-" + Bun.hash.xxHash3(JSON.stringify([masked, edge, start])).toString(16);
}

function opaque({ data, format }) {
  if (format === "r8") return false;
  for (let at = 3; at < data.length; at += 4) if (data[at] < 255) return false;
  return true;
}

function read(name) {
  try {
    return JSON.parse(readFileSync(folder("status", name), "utf8"));
  } catch {
    return null;
  }
}

export function progress(image, masked, config) {
  const name = statusName(image, masked, config), state = read(name);
  if (state) return state;
  try {
    const settings = name.slice(name.indexOf("-")), others = readdirSync(folder("status")).filter(other => other.endsWith(settings)).map(read);
    const running = others.filter(other => other && !other.failed);
    return running.length === 1 ? running[0] : null;
  } catch {
    return null;
  }
}

function attempt(job, signal) {
  const { promise, resolve } = Promise.withResolvers();
  const file = fileURLToPath(new URL("./matte-job.js", import.meta.url));
  const child = Bun.spawn([process.execPath, file], {
    cwd: dirname(file), env: process.env, stdio: ["ignore", "ignore", "ignore"], serialization: "advanced", signal, killSignal: "SIGKILL", windowsHide: true, ipc: resolve,
    onExit: (_, code, killed) => resolve({ retry: true, error: killed === "SIGKILL" ? "out of memory" : `The process ended with ${killed ?? code}` }),
  });
  child.send(job);
  return promise;
}

async function separate(job, signal) {
  const standin = process.env.GEMMA_MATTE;
  make(folder("status"));
  note(job.status, { stage: "Starting" });
  let failed;
  try {
    for (const gpu of [true, false]) {
      const { result, error, retry } = await attempt({ ...job, standin, gpu }, signal);
      signal.throwIfAborted();
      if (result) return result;
      if (retry && gpu) continue;
      throw failed = !retry ? error : crowded.test(error) ? exhausted : `The models failed: ${error.split("\n")[0]}`;
    }
  } finally {
    if (failed) note(job.status, { failed });
    else rmSync(folder("status", job.status), { force: true });
  }
}

export const absent = (masked, edge) => missing([...masked ? [] : ["subject"], ...edge > 0 ? ["edges"] : []]);

export async function cutOut({ inputs: { image, mask }, config, previous, signal }) {
  if (!image || mask === null) return null;
  const pressed = previous && previous.config.start !== config.start;
  if (!pressed && !process.env.GEMMA_MATTE && absent(!!mask, config.edge).length) return null;
  const picture = pixels(image), size = { width: picture.width, height: picture.height };
  const cover = mask && pixels(mask), rough = mask && coverage(cover, size, { channel: opaque(cover) ? "Luminance" : "Alpha", feather: 0 });
  const { data, mask: level } = await separate({
    picture: { ...size, data: picture.data }, rough, edge: Math.min(4, Math.max(0, config.edge / 100)), status: statusName(image, !!mask, config),
  }, signal);
  return { image: createTexture(size, data), mask: createTexture({ ...size, format: "r8" }, level) };
}
