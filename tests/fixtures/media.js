import { createMesh, createTexture, mesh, number, texture, vector } from "@gemma/core";

const attributes = { position: vector(3), weight: number() };
export default {
  name: "Media sample",
  outputs: {
    image: texture({ width: 2, height: 1 }),
    depth: texture({ width: 2, height: 2 }),
    points: mesh(attributes),
  },
  execute: () => ({
    image: createTexture({ width: 2, height: 1 }, [255, 0, 0, 255, 0, 255, 0, 255]),
    depth: createTexture({ format: "r32f", width: 2, height: 2 }, [0, 0.25, 0.5, -1]),
    points: createMesh(attributes, { position: [0, 0, 0, 1, 0, 0], weight: [0.3, 0.7] }),
  }),
};
