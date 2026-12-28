import { writeFileSync } from "node:fs";
import { setPriority } from "node:os";
import type { Report } from "./onnx-files.ts";

export interface Reply<Result> { readonly result?: Result; readonly error?: string; readonly retry?: boolean }

const wordsOf = (error: unknown) => error instanceof Error ? error.message : error && typeof error === "object" && "reason" in error ? error.reason : error;
export const report: Report = (stage, done, total) => process.send?.({ report: { stage, ...total && { done, total } } });

export function attend<Order, Result>(work: (order: Order) => Promise<Result>, once = false) {
  try {
    setPriority(10);
    if (process.platform === "linux") writeFileSync("/proc/self/oom_score_adj", "800");
  } catch {}
  const idle = once ? null : setTimeout(() => process.exit(), 60_000);
  let turn = Promise.resolve();
  process.on("disconnect", () => process.exit());
  process.on("message", (order: Order) => {
    turn = turn.then(async () => {
      idle?.refresh();
      let reply: Reply<Result>;
      try {
        reply = { result: await work(order) };
      } catch (error) {
        reply = typeof error === "string" ? { error } : { retry: true, error: String(wordsOf(error)) };
      }
      idle?.refresh();
      process.send?.(reply, () => { if (once) process.exit(); });
    });
  });
}
