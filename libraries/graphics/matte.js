import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createTexture, readBuffer } from "@gemma/core";
import { coverage, stencil } from "./pixels.js";

const pixels = (image, format = "rgba8") => ({ ...image.texture, format, data: readBuffer(image, format) });
const crowded = /out of (device |host )?memory|OUT_OF_\w*MEMORY|allocat|insufficient|Invalid Buffer/i;
const exhausted = "There is not enough free memory for this picture. Close other programs and try again";

function opaque({ data }) {
  for (let at = 3; at < data.length; at += 4) if (data[at] < 255) return false;
  return true;
}

function attempt(job, signal, report) {
  const { promise, resolve } = Promise.withResolvers();
  const file = fileURLToPath(new URL("./matte-job.js", import.meta.url));
  const child = Bun.spawn([process.execPath, file], {
    cwd: dirname(file), env: process.env, stdio: ["ignore", "ignore", "ignore"], serialization: "advanced", signal, killSignal: "SIGKILL", windowsHide: true,
    ipc: message => message.report ? report(message.report) : resolve(message),
    onExit: (_, code, killed) => resolve({ retry: true, error: killed === "SIGKILL" ? "out of memory" : `The process ended with ${killed ?? code}` }),
  });
  child.send(job);
  return promise;
}

async function separate(job, signal, report) {
  for (const gpu of [true, false]) {
    const { result, error, retry } = await attempt({ ...job, gpu }, signal, report);
    signal.throwIfAborted();
    if (result) return result;
    if (retry && gpu) continue;
    throw !retry ? error : crowded.test(error) ? exhausted : `The models failed: ${error.split("\n")[0]}`;
  }
}

export const absent = (models, masked, edge) => models.missing([...masked ? [] : ["subject"], ...edge > 0 ? ["edges"] : []]);

export async function cutOut({ inputs: { image, mask, edge }, config, previous, signal, report }, models) {
  if (!image || mask === null || edge === null) return null;
  const pressed = previous && previous.config.start !== config.start;
  if (!pressed && absent(models, !!mask, edge).length) return null;
  const picture = pixels(image), size = { width: picture.width, height: picture.height };
  const rough = mask && coverage(stencil(mask, opaque(pixels(mask)) ? "Luminance" : "Alpha", pixels), size, { feather: 0 });
  const { data, mask: level } = await separate({
    module: models.module, picture: { ...size, data: picture.data }, rough, edge: Math.min(4, Math.max(0, edge / 100)),
  }, signal, report);
  return { image: createTexture(size, data), mask: createTexture({ ...size, format: "r8" }, level) };
}
