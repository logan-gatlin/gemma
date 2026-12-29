import { expect, spyOn, test } from "bun:test";
import { serialize, deserialize } from "bun:jsc";
import ferry from "../src/ferry.ts";

test("a moving picture keeps its value, routing and exact last pixels", () => {
  for (const source of [new Uint8Array([20, 57, 2, 63]), new Float16Array([3, 0.25, -1, 1])]) {
    const format = source instanceof Uint8Array ? "rgba8" : "rgba16f";
    const handle = { texture: { width: 1, height: 1, format } };
    const wire = ferry({
      serialize, deserialize, sameValue: Object.is,
      pack: (data: unknown) => ({ value: [1, "hello"], media: [{ handle, data }] }),
      unpack: ({ value, media }: { value: unknown; media: { data: unknown }[] }) => ({ value: [value, media[0].data] }),
    } as unknown as Parameters<typeof ferry>[0]);
    using now = spyOn(performance, "now").mockReturnValue(0);
    wire.thin({ image: { far: 1 } });
    wire.give("image", source, new Set(["near", "far"]), false, "group");
    const sent = wire.take();
    expect(sent.gifts?.map(([, to]) => to)).toEqual([["near"], ["far"]]);
    const moving = wire.opened(sent.blocks[1]);
    expect(moving.value).toEqual([[1, "hello"], source]);
    now.mockReturnValue(80);
    expect(wire.take().blocks).toHaveLength(0);
    now.mockReturnValue(100);
    const last = wire.take();
    expect(last.blocks).toHaveLength(1);
    const exact = wire.opened(last.blocks[0]);
    expect(exact.value).toEqual(moving.value);
    expect(exact.order).toBeGreaterThan(moving.order);
    expect(wire.owes()).toBe(false);
    wire.retry(["image"]);
    const retried = wire.opened(wire.take().blocks[0]);
    expect(retried.value).toEqual(exact.value);
    expect(retried.order).toBeGreaterThan(exact.order);
  }
});

test("new handles and timestamps cannot postpone a frozen picture's exact pixels", () => {
  const handle = { texture: { width: 1, height: 1, format: "rgba8" } };
  const wire = ferry({
    serialize, deserialize, sameValue: Object.is,
    pack: (data: Uint8Array) => ({ value: 1, media: [{ handle, data }] }),
    unpack: ({ media }: { media: { data: unknown }[] }) => ({ value: media[0].data }),
  } as unknown as Parameters<typeof ferry>[0]);
  using now = spyOn(performance, "now");
  wire.thin({ image: { far: 1 } });
  for (let i = 0; i <= 180; i++) {
    now.mockReturnValue(i * 1000 / 60);
    const pixels = new Uint8Array([3, 5, i === 180 ? 4 : 6, 255]);
    wire.give("image", pixels, new Set(["far"]), false, "group", i);
    const [block] = wire.take().blocks;
    expect(block[0] === 71).toBe(i < 6 || i === 180);
    expect(wire.opened(block)).toMatchObject({ at: i, value: pixels });
    if (i === 90) {
      wire.give("image", pixels.slice(), new Set(["far"]), false, "group", i);
      expect(wire.take().blocks).toHaveLength(0);
      wire.retry(["image"]);
      expect(wire.take().blocks).toHaveLength(1);
    }
  }
});
