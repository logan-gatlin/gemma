import { array, number, transform, transforms, vector } from "@gemma/core";
import { Surface, surfacePoints } from "@gemma/scene/surface.js";
import { flatten } from "@gemma/graphics";
import { Pieces } from "@gemma/scene/attachment.js";

export default {
  name: "Raised Artwork",
  config: { height: 0.01 },
  inputs: { mesh: Surface, parent: transform(3), pieces: Pieces },
  outputs: { lines: array(array(vector(3))) },
  execute({ inputs: { mesh, parent, pieces }, config: { height } }) {
    if (!mesh || !parent || !pieces) return null;
    const find = surfacePoints(mesh);
    const lift = (face, u, v) => {
      const { position, normal } = find(face, u, v);
      return transforms.point(parent, position.map((n, i) => n + height * normal[i]));
    };
    const lines = pieces.flatMap(({ face, size: [w, h], drawing }) =>
      drawing.layers.flatMap(({ path }) =>
        flatten(path, 0.001).map(({ points }) => points.map(([x, y]) => lift(face, x / w, y / h)))));
    return { lines };
  },
};
