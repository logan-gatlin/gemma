import { writeFileSync } from "node:fs";
import { setPriority } from "node:os";
import { cutout, tidy } from "./matte-pixels.ts";
import type { Order, Reply } from "./matte.ts";
import type { Job } from "./matte-models.ts";
import type { Report } from "./onnx-files.ts";

function yielding() {
  try {
    setPriority(10);
    if (process.platform === "linux") writeFileSync("/proc/self/oom_score_adj", "800");
  } catch {}
}

const wordsOf = (error: unknown) => error instanceof Error ? error.message : error && typeof error === "object" && "reason" in error ? error.reason : error;
const report: Report = (stage, done, total) => process.send?.({ report: { stage, ...total && { done, total } } });

process.on("disconnect", () => process.exit());
process.once("message", async ({ module, ...job }: Order) => {
  yielding();
  let reply: Reply;
  try {
    const { separate }: { separate(job: Job, report: Report): Promise<Uint8Array> } = await import(module), level = await separate(job, report);
    report("Cleaning the colors");
    reply = { result: cutout(job.picture, tidy(level)) };
  } catch (error) {
    reply = typeof error === "string" ? { error } : { retry: true, error: String(wordsOf(error)) };
  }
  process.send?.(reply, () => process.exit());
});
