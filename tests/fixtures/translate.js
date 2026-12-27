import { array, struct, vector, setting, typeOf } from "@gemma/core";

const Positioned = struct({ position: vector(3) });

export default {
  name: "Translate",
  settings: { offset: setting(vector(3), [1, 0, 0]) },
  inputs: { points: array(Positioned) },
  outputs: () => ({ translated: typeOf("points") }),
  execute({ points, offset }) {
    if (points === null) return null;
    const translated = points.map(point => ({
      ...point,
      position: point.position.map((x, i) => x + offset[i]),
    }));
    return { translated };
  },
};
