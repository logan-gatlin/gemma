import { array, dimension, texture, textureFromPixels, vector } from "@gemma/core";

const width = dimension();
const height = dimension();
export default {
  name: "To texture",
  inputs: { pixels: array(array(vector(4), width), height) },
  outputs: { image: texture({ format: "rgba8", width, height }) },
  execute: ({ inputs }) => ({ image: textureFromPixels(inputs.pixels) }),
};
