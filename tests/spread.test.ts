import { expect, test } from "bun:test";
import * as core from "../libraries/core/internal.ts";
import lists from "../src/lists.ts";
import rows from "../src/rows.ts";
import values from "../src/values.ts";
import type { Shared, Weaver } from "../src/types.ts";

const weaver: Weaver = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F };
const columns = lists(weaver);
const { spreadValues, limited, cableLimits } = values({ lists: columns, weaver, make: { rows }, Refused: class extends TypeError {} } as Shared);

test("four numbers keep their range when a port also takes a color", () => {
  const color = { ...core.color(), type: "vector" as const }, list = core.array(core.number()), notes = [33, 36, 28, 31];
  const input = core.union(color, list);
  expect(limited(cableLimits(input, list), notes)).toEqual(notes);
  expect(limited(cableLimits(input, color), notes)).toEqual([1, 1, 1, 1]);
  expect(limited(core.union(color, core.array(core.any()), core.vector(4)), notes)).toEqual(notes);
  expect(limited(cableLimits(core.array(input), core.array(list)), [notes])).toEqual([notes]);
  expect(limited(cableLimits(core.array(input), core.array(color)), [notes])).toEqual([[1, 1, 1, 1]]);
});

test("an unknown list reaches a scalar port one row at a time", () => {
  const numbers = columns.gather(Array.from({ length: 69 }, (_, i) => i));
  expect(spreadValues(core.number(), [numbers])).toBe(numbers);
  expect(spreadValues(core.number(), [1, [2, null, 3], [], 4])).toEqual([1, 2, null, 3, 4]);
  expect(spreadValues(core.array(core.number()), [numbers])).toEqual([numbers]);
});

test("dictionary values take limits like named fields", () => {
  const part = { ...core.number(), min: 0, max: 1 };
  const limits = { ...core.struct({ z: part, raw: core.number() }), index: part };
  expect(limited(limits, { z: 4, raw: 4, other: 4 })).toEqual({ z: 1, raw: 4, other: 1 });
});

test("an unknown pair stays together at a vector input", () => {
  const input = core.vector(2);
  expect(spreadValues(input, [[1, 2]])).toEqual([[1, 2]]);
  expect(spreadValues(input, [[[1, 2], [3, 4]]])).toEqual([[1, 2], [3, 4]]);
});
