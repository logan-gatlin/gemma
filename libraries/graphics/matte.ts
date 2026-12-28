import { signal, type Picture } from "@gemma/core";
import { again } from "@gemma/core/internal.ts";
import { told } from "./model-card.ts";
import { faultOf, helper } from "./onnx-helper.ts";
import { pixelsAs } from "./pass.ts";
import { coverage, stencil } from "./pixels.ts";
import type { cutout } from "./matte-pixels.ts";
import type { Job } from "./matte-models.ts";
import type { Models } from "./matte-sources.ts";
import type { Reply } from "./onnx-job.ts";
import type { Tell } from "./model-card.ts";

export interface Order extends Job { readonly module: string }
type Cut = Reply<ReturnType<typeof cutout>>;
interface Cutting { readonly image: Picture | null; readonly mask?: Picture | null; readonly edgeWidth: number | null }

function opaque(data: Uint8Array) {
  for (let at = 3; at < data.length; at += 4) if (data[at] < 255) return false;
  return true;
}

function attempt(job: Order, signal: AbortSignal, tell: Tell) {
  const { promise, resolve } = Promise.withResolvers<Cut>();
  helper<Cut | { readonly report: Parameters<Tell>[0] }>(new URL("./matte-job.ts", import.meta.url), {
    signal, heard: said => "report" in said ? tell(said.report) : resolve(said), ended: error => resolve({ retry: true, error }),
  }).send(job);
  return promise;
}

async function separate(job: Omit<Order, "gpu">, signal: AbortSignal, tell: Tell, gpu = true): Promise<ReturnType<typeof cutout>> {
  const { result, error = "", retry } = await attempt({ ...job, gpu }, signal, tell);
  signal.throwIfAborted();
  if (result) return result;
  if (retry && gpu) return separate(job, signal, tell, false);
  throw retry ? faultOf(error, "The models") : error;
}

export const widest = 0.06;
export const absent = (models: Models, masked: boolean, edge: number) => models.missing([...masked ? [] : ["subject"] as const, ...edge > 0 ? ["edges"] as const : []]);

export async function cutOut({ image, mask, edgeWidth: edge }: Cutting, models: Models) {
  if (!image || mask === null || edge === null || !again() && absent(models, !!mask, edge).length) return null;
  const { width, height } = image, size = { width, height };
  const rough = mask ? coverage(stencil(mask, opaque(pixelsAs(mask, "rgba8")) ? "Luminance" : "Alpha"), size) : null;
  const { data, mask: level } = await separate({
    module: models.module, picture: { ...size, data: pixelsAs(image, "rgba8") }, rough, edge,
  }, signal(), told).finally(() => told(null));
  return { image: { ...size, data }, mask: { ...size, data: level } };
}
