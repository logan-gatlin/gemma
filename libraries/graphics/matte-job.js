import { writeFileSync } from "node:fs";
import { setPriority } from "node:os";
import { cutout, tidy } from "./matte-pixels.js";

function yielding() {
  try {
    setPriority(10);
    if (process.platform === "linux") writeFileSync("/proc/self/oom_score_adj", "800");
  } catch {}
}

const report = (stage, done, total) => process.send({ report: { stage, ...total && { done, total } } });

process.on("disconnect", () => process.exit());
process.once("message", async ({ module, ...job }) => {
  yielding();
  let reply;
  try {
    const level = await (await import(module)).separate(job, report);
    report("Cleaning the colors");
    reply = { result: cutout(job.picture, tidy(level)) };
  } catch (error) {
    reply = typeof error === "string" ? { error } : { retry: true, error: String(error.reason ?? error.message ?? error) };
  }
  process.send(reply, () => process.exit());
});
