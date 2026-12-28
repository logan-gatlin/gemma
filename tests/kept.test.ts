import { expect, test } from "bun:test";
import { rmSync } from "node:fs";
import { resolve } from "node:path";
import { deserialize, serialize } from "node:v8";
import addresses from "../src/addresses.ts";
import schemes from "../src/schemes.ts";

test("a first read after reset catches up with a kept write still on its way", async () => {
  const key = resolve("target", crypto.randomUUID()), files = schemes({ resolve, serialize, deserialize } as Parameters<typeof schemes>[0]);
  const news: unknown[] = [];
  let finish!: () => Promise<void>, stamp = "";
  const office = {
    post(_: string, path: string, order: number, bytes: Buffer) {
      finish = async () => {
        await Bun.write(path, bytes);
        stamp = "saved";
        news.push(["written", path, order, order, stamp, null, false]);
      };
    },
    news: () => news.splice(0),
  };
  const io = addresses({
    schemes: { ...files, labelled: () => ({ kind: "kept", name: key }) },
    clocks: { wall: () => performance.now() }, watch: { node: { id: "a", draft: {} } },
    office: () => office,
    disk: { look: async () => stamp }, closing: { expired: () => false, done() {} }, radio: { release() {}, reset() {} },
    mode: () => "live", place: () => undefined, note: (act: () => void) => act(),
  } as unknown as Parameters<typeof addresses>[0]);
  const read = () => {
    try { return io.outside.keep("reply"); }
    catch (error) { if ((error as { passing?: string }).passing !== "late") throw error; }
  };
  io.outside.keep("reply", "new");
  io.reset();
  read();
  while (io.busy() > 1) await Bun.sleep(1);
  try {
    await finish();
    io.gather();
    read();
    while (io.busy()) await Bun.sleep(1);
    expect(read()).toBe("new");
  } finally { rmSync(key, { force: true }); }
});
