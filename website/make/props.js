import { color, input, number, string, vector } from "@gemma/core";

export default {
  inputs: {
    speed: input(number({ min: 0, max: 20 }), 12.5), size: input(number(), 18), place: input(vector(2), [3, 4]),
    ink: input(color(), [1, 0.55, 0.2, 1]), name: input(string(), "Ada"), way: input(string(), "Ride"),
    level: input(number({ min: 0, max: 1 }), 0.5), width: input(number(), 12), height: input(number(), 5),
  },
  outputs: { area: number() },
  execute: ({ width, height }) => ({ area: width * height }),
};
