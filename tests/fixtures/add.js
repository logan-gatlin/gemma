import { dimension, vector } from "@gemma/core";

const N = dimension();
export default {
  name: "Add",
  inputs: { a: vector(N), b: vector(N) },
  outputs: { sum: vector(N) },
  execute({ inputs: { a, b } }) {
    if (a === null || b === null) return null;
    return { sum: a.map((x, i) => x + b[i]) };
  },
};
