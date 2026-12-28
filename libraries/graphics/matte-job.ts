import { cutout, tidy } from "./matte-pixels.ts";
import { attend, report } from "./onnx-job.ts";
import type { Order } from "./matte.ts";
import type { Job } from "./matte-models.ts";
import type { Report } from "./onnx-files.ts";

attend(async ({ module, ...job }: Order) => {
  const { separate }: { separate(job: Job, report: Report): Promise<Uint8Array> } = await import(module), level = await separate(job, report);
  report("Cleaning the colors");
  return cutout(job.picture, tidy(level));
}, true);
