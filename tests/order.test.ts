import { expect, test } from "bun:test";
import { numericOrder } from "../libraries/basics/order.ts";

test("numbers keep their exact order, with ties and gaps in input order", () => {
  const edge = [NaN, 0, -0, 1, -1, 1 + Number.EPSILON, -1 - Number.EPSILON, Number.MIN_VALUE, -Number.MIN_VALUE, Number.MAX_VALUE, -Number.MAX_VALUE];
  const keys = Float64Array.from({ length: 16384 }, (_, i) => i % 3 ? edge[i % edge.length] : Math.sin(i) * 2 ** (i % 2048 - 1024));
  for (const falling of [false, true]) {
    const expected = Array.from(keys.keys()).sort((a, b) => {
      const x = keys[a], y = keys[b];
      if (Number.isNaN(x) || Number.isNaN(y)) return Number(Number.isNaN(x)) - Number(Number.isNaN(y));
      return falling ? y - x : x - y;
    });
    expect(Array.from(numericOrder(keys, falling))).toEqual(expected);
  }
});
