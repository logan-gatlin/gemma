import { expect, test } from "bun:test";
import { light } from "../libraries/core/internal.ts";
import pictures from "../src/pictures.ts";
import { shrink } from "../src/shrink.ts";

const [width, height] = [203, 131], data = Uint8Array.from({ length: 4 * width * height }, (_, i) => i * 7919 % 251);

test("a small picture made in strips has the same bytes as one made at once", () => {
  const shades = Uint8Array.from({ length: 65536 }, (_, n) => 255 * light.display(n / 65535) + 0.5);
  const made = (...cuts: number[]) => {
    const out = new Uint8ClampedArray(4 * 48 * 33);
    for (const [i, from] of [0, ...cuts].entries()) shrink({ width, height, columns: 48, rows: 33, linear: false, data, out, light: light.bytes, shades }, from, cuts[i] ?? 33).forEach(() => {});
    return out;
  };
  expect(made(5, 6, 20)).toEqual(made());
});

test("a card that shows a picture in several sizes makes every size once", () => {
  let now = 0;
  const handle = { width, height }, watch: { node?: object } = {}, late = (error: unknown) => error;
  const api = pictures(1e8)({
    lists: { isFar: () => false }, buffers: new WeakMap([[handle, data]]), about: new WeakMap([[handle, { texture: { ...handle, format: "rgba8" } }]]),
    watch, isLate: () => false, isUnmade: () => false, Retold: Error, troubleOf: late, trace: String, fail: String, drawn: {}, wall: () => now++, goOn: () => true,
  } as unknown as Parameters<ReturnType<typeof pictures>>[0]);
  api.patient("preview");
  watch.node = { id: "card", display: true };
  const found = new Map<number, unknown>(), sizes = [80, 40, 20, 10];
  api.begin("card");
  for (let round = 0; round < 1000; round++, api.flush()) {
    for (const size of sizes) try {
      api.slice();
      const view = api.viewOf(handle as unknown as Parameters<typeof api.viewOf>[0], false, [size, size]);
      expect(found.get(size) ?? view).toBe(view);
      found.set(size, view);
    } catch (error) {
      if (!Object.hasOwn(error as object, "passing")) throw error;
      expect(found.has(size)).toBe(false);
    }
  }
  expect(found.size).toBe(4);
});
