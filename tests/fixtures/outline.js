import { array, input, transform, transforms, union, vector } from "@gemma/core";

export default {
  name: "Outline",
  inputs: {
    transform: union(transform(2), transform(3)),
    path: input(array(vector(2)), [[0, 0], [1, 0], [1, 1]]),
  },
  outputs: { path: array(vector(3)) },
  execute({ transform, path }) {
    return { path: path.map(([x, y]) => transforms.join(transform, transforms.from({ position: [x, y, 0] })).origin) };
  },
};
