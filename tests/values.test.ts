import { expect, test } from "bun:test";
import * as core from "../libraries/core/internal.ts";
import type { Kind } from "../libraries/core/types.ts";
import { weaver as page } from "../page/weaver.ts";
import lists from "../src/lists.ts";
import rows from "../src/rows.ts";
import values from "../src/values.ts";
import type { Shared, Weaver } from "../src/types.ts";

const weaver: Weaver = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F };
const columns = lists(weaver);
const { limited, cableLimits, convert, answerOf } = values({ lists: columns, weaver, make: { rows }, Refused: class extends TypeError {} } as Shared);

test("a conversion only touches the matching union member", () => {
  const pair = { type: "tuple", parts: [core.boolean(), core.string()] } as unknown as Kind;
  const value = [true, "x"];
  const each = { choose: { union: [core.boolean(), pair], ways: ["number" as const, null] } };
  expect(convert({ each }, [true, value])).toEqual([1, value]);
});

test("four numbers keep their range when a port also takes a color", () => {
  const color = { ...core.color(), type: "vector" as const }, list = core.array(core.number()), notes = [33, 36, 28, 31];
  const input = core.union(color, list);
  expect(limited(cableLimits(input, list), notes)).toEqual(notes);
  expect(limited(cableLimits(input, color), notes)).toEqual([1, 1, 1, 1]);
  expect(limited(core.union(color, core.array(core.any()), core.vector(4)), notes)).toEqual(notes);
  expect(limited(cableLimits(core.array(input), core.array(list)), [notes])).toEqual([notes]);
  expect(limited(cableLimits(core.array(input), core.array(color)), [notes])).toEqual([[1, 1, 1, 1]]);
});

test("dictionary values take limits like named fields", () => {
  const part = { ...core.number(), min: 0, max: 1 };
  const limits = { ...core.struct({ z: part, raw: core.number() }), index: part };
  expect(limited(limits, { z: 4, raw: 4, other: 4 })).toEqual({ z: 1, raw: 4, other: 1 });
});

test("packing, copying and sending a column keep undefined apart from null", () => {
  for (const engine of [weaver, page(() => undefined)]) {
    const columns = lists(engine);
    for (const item of [1, false, "name", [1, 2], { x: 1, y: 2 }]) {
      const values = Array.from({ length: 2048 }, (_, i) => i === 1 ? undefined : i === 2 ? null : item);
      const packed = columns.gather(values);
      if (!columns.isPacked(packed)) throw Error("Not packed");
      const copy = columns.load(structuredClone(columns.send(packed)));
      expect(columns.at(copy, 1)).toBeUndefined();
      expect(columns.at(copy, 2)).toBeNull();
      expect(columns.equal(copy, values)).toBe(true);
      expect(columns.equal(copy, packed)).toBe(true);
      const changed = columns.gather(values.with(1, null));
      expect(columns.equal(copy, changed)).toBe(false);
      expect(columns.open(columns.thin(copy, [2, 1, 0]))).toEqual([null, undefined, item]);
    }
  }
});

test("a picture from a reused array keeps its own pixels and dimensions", () => {
  const data = new Float16Array(4 * 1024 * 1024);
  const picture = (width: number) => (answerOf({ image: { width, height: 1024 * 1024 / width, data } }) as { image: { width: number; data: Float16Array } }).image;
  const first = picture(1024);
  expect(picture(1024)).toBe(first);
  data[data.length - 1] = 1;
  expect(picture(1024).data.at(-1)).toBe(1);
  expect(first.data.at(-1)).toBe(0);
  expect(picture(2048).width).toBe(2048);
});
