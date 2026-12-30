import { expect, test } from "bun:test";
import { AsyncLocalStorage } from "../page/shims.ts";

test("overlapping web calls resume and clean up in their own context", async () => {
  const active = new AsyncLocalStorage<string>();
  const call = (name: string) => active.run(name, async () => {
    await Promise.resolve();
    return active.getStore();
  });
  expect(await Promise.all([call("first"), call("second")])).toEqual(["first", "second"]);
  expect(active.getStore()).toBeUndefined();
});
