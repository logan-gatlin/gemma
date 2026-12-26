import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createTexture, type Picture } from "@gemma/core";
import { pixels } from "./monitor.ts";
import { coverage, stencil } from "./pixels.ts";
import type { cutout, Image } from "./matte-pixels.ts";
import type { Job } from "./matte-models.ts";
import type { Models } from "./matte-sources.ts";
import type { Progress } from "./model-card.ts";

export interface Order extends Job { readonly module: string }
export interface Reply { readonly result?: ReturnType<typeof cutout>; readonly error?: string; readonly retry?: boolean }
interface Cutting {
  readonly inputs: { readonly image: Picture | null; readonly mask: Picture | null; readonly edgeWidth: number | null }; readonly connected: readonly string[];
  readonly again: boolean; readonly signal: AbortSignal; report(progress: Progress | null): void;
}

const crowded = /out of (device |host )?memory|OUT_OF_\w*MEMORY|allocat|insufficient|Invalid Buffer/i;
const exhausted = "There is not enough free memory for this picture. Close other programs and try again.";

function opaque({ data }: Pick<Image, "data">) {
  for (let at = 3; at < data.length; at += 4) if (data[at] < 255) return false;
  return true;
}

function attempt(job: Order, signal: AbortSignal, report: Cutting["report"]) {
  const { promise, resolve } = Promise.withResolvers<Reply>();
  const file = fileURLToPath(new URL("./matte-job.ts", import.meta.url));
  const child = Bun.spawn([process.execPath, file], {
    cwd: dirname(file), env: process.env, stdio: ["ignore", "ignore", "ignore"], serialization: "advanced", signal, killSignal: "SIGKILL", windowsHide: true,
    ipc: (message: Reply | { readonly report: Progress }) => "report" in message ? report(message.report) : resolve(message),
    onExit: (_, code, killed) => resolve({ retry: true, error: String(killed) === "SIGKILL" ? "out of memory" : `The process ended with ${killed ?? code}` }),
  });
  child.send(job);
  return promise;
}

async function separate(job: Omit<Order, "gpu">, signal: AbortSignal, report: Cutting["report"], gpu = true): Promise<ReturnType<typeof cutout>> {
  const { result, error = "", retry } = await attempt({ ...job, gpu }, signal, report);
  signal.throwIfAborted();
  if (result) return result;
  if (retry && gpu) return separate(job, signal, report, false);
  throw !retry ? error : crowded.test(error) ? exhausted : `The models failed: ${error.split("\n")[0]}`;
}

export const widest = 0.06;
export const absent = (models: Models, masked: boolean, edge: number) => models.missing([...masked ? [] : ["subject"] as const, ...edge > 0 ? ["edges"] as const : []]);

export async function cutOut({ inputs: { image, mask, edgeWidth: edge }, connected, again, signal, report }: Cutting, models: Models) {
  if (!image || !mask && connected.includes("mask") || edge === null || !again && absent(models, !!mask, edge).length) return null;
  const picture = pixels(image), size = { width: picture.width, height: picture.height };
  const rough = mask && coverage(stencil(mask, opaque(pixels(mask)) ? "Luminance" : "Alpha", pixels), size);
  const { data, mask: level } = await separate({
    module: models.module, picture: { ...size, data: picture.data }, rough, edge: Math.min(widest, Math.max(0, edge)),
  }, signal, report).finally(() => report(null));
  return { image: createTexture(size, data), mask: createTexture({ ...size, format: "r8" }, level) };
}
