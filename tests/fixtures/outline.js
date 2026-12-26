import { array, input, transform, transforms, union, vector } from "@gemma/core";

export default {
  name: "Outline",
  inputs: {
    transform: union(transform(2), transform(3)),
    path: input(array(vector(2)), [[0, 0], [1, 0], [1, 1]]),
  },
  outputs: { path: array(vector(3)) },
  execute({ transform, path }) {
    const solid = transforms.solid(transform);
    return { path: path.map(p => transforms.point(solid, p)) };
  },
};
