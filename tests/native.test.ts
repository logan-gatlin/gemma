import { expect, test } from "bun:test";
import * as bun from "bun:jsc";
import type { Kind } from "../libraries/core/types.ts";
import * as page from "../page/shims.ts";
import lists from "../src/lists.ts";
import late from "../src/late.ts";
import media from "../src/media.ts";
import pictures from "../src/pictures.ts";
import rows from "../src/rows.ts";
import schemes from "../src/schemes.ts";
import values from "../src/values.ts";
import { isSound } from "../src/streams.ts";
import type { Shared, Weaver } from "../src/types.ts";

const weaver: Weaver = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F };
const shared = { lists: lists(weaver), weaver, isSound, clocks: { wall: Date.now }, watch: {}, make: { rows, late, pictures: pictures(1e8) }, Refused: class extends TypeError {} } as unknown as Shared;
const api = values(shared);

test("the previous tick and a process or page copy keep the entries, order, and bytes", () => {
  const bytes = new BigUint64Array(new SharedArrayBuffer(16)), when = new Date(42), set = new Set([when, undefined, null]);
  bytes.set([2n, 3n]);
  const value = new Map([[bytes, set]]), old = api.snapshot(value, "value", true);
  expect(api.sameValue(value, old)).toBe(true);
  when.setTime(43);
  expect(api.sameValue(value, old)).toBe(false);
  bytes[0] = 9n;
  set.clear();
  for (const codec of [bun, page]) {
    const files = schemes({ ...api, ...codec } as Parameters<typeof schemes>[0]);
    expect(api.sameValue(files.lent({ kind: "kept" }, files.packed(old)), old)).toBe(true);
    const { pack, unpack } = media({ ...shared, ...api, ...codec } as Parameters<typeof media>[0]);
    const packet = pack(old, { cuts: true });
    const { value } = unpack(codec.deserialize(new Uint8Array(codec.serialize(packet))) as typeof packet);
    expect(api.sameValue(value, old)).toBe(true);
    const [[key, entries]] = value as typeof old;
    expect(key[0]).toBe(2n);
    expect([...entries]).toEqual([new Date(42), undefined, null]);
  }
});

test("a tuple from unknown stays together and is checked to the bottom of a tree", () => {
  const pair = api.common({ type: "tuple", parts: [
    { type: "template", texts: ["#", ""], parts: [{ type: "string" }] },
    { type: "recursive", id: 0, body: { type: "struct", fields: {
      data: { type: "typed", array: "Uint8Array", parts: [{ type: "buffer", shared: false }] },
      children: { type: "array", items: { type: "reference", id: 0 } },
    } } },
  ] } as unknown as Kind);
  const data = new Uint8Array([1]), row = ["#a", { data, children: [{ data, children: [] }] }];
  expect(api.checkedValue(pair, row, "input")).toEqual(row);
  expect(() => api.checkedValue(pair, ["a", row[1]], "input")).toThrow("text");
  expect(() => api.checkedValue(pair, ["#a", { data, children: [{ data: [2], children: [] }] }], "input")).toThrow("Uint8Array");
});
