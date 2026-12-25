import { input, number } from "@gemma/core";
import { measure, path, polyline, together } from "@gemma/graphics";

export default {
  name: "Beads",
  inputs: { path: path(), gap: input(number(), 40) },
  outputs: { path: path() },
  execute({ inputs: { path, gap } }) {
    if (path === null || !(gap > 0)) return null;
    const { length, at } = measure(path), count = length ? Math.floor(length / gap) + 1 : 0;
    const places = Array.from({ length: count }, (_, i) => at(i * gap).position);
    return { path: together(places.map(place => polyline([place]))) };
  },
};
