import { input, number } from "@gemma/core";
import { path, through } from "@gemma/graphics";

export default {
  name: "Wave",
  inputs: { height: input(number(), 100) },
  outputs: { path: path() },
  execute({ inputs: { height } }) {
    if (height === null) return null;
    const points = Array.from({ length: 9 }, (_, i) => [100 * i - 400, i % 2 ? height : -height]);
    return { path: { contours: [through(points)] } };
  },
};
