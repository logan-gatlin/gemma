import { array, createTexture, input, number, texture, vector } from "@gemma/core";
import { cameraShape, unproject } from "../../libraries/scene/view.js";

const centers = [[0, 1, 0], [-2.5, 1, -2], [2.5, 1, -3]];
const minus = (a, b) => a.map((n, i) => n - b[i]);

function rays(camera, width, height) {
  const at = (column, row, depth) => unproject(camera, [
    (column + 0.5) / width * camera.frame[0], (row + 0.5) / height * camera.frame[1],
  ], depth);
  const spread = read => {
    const first = read(0, 0);
    return [first, minus(read(1, 0), first), minus(read(0, 1), first)];
  };
  return [spread((c, r) => at(c, r, 0)), spread((c, r) => minus(at(c, r, 1), at(c, r, 0)))];
}

export default {
  name: "Balls",
  inputs: { camera: cameraShape, radius: input(number(), 1) },
  outputs: { centers: array(vector(3), 3), depths: texture({ format: "r32f" }) },
  execute({ inputs: { camera, radius } }) {
    if (camera === null || radius === null) return null;
    const { frame, near, far } = camera, width = 160, height = Math.max(1, Math.round(width * frame[1] / frame[0]));
    const [start, along] = rays(camera, width, height), depths = new Float32Array(width * height).fill(far);
    for (let row = 0; row < height; row++) for (let column = 0; column < width; column++) {
      const at = (spread, i) => spread[0][i] + column * spread[1][i] + row * spread[2][i];
      const x = at(start, 0), y = at(start, 1), z = at(start, 2), dx = at(along, 0), dy = at(along, 1), dz = at(along, 2);
      let nearest = far;
      const meet = depth => { if (depth >= near && depth < nearest) nearest = depth; };
      meet(-y / dy);
      for (const center of centers) {
        const ox = x - center[0], oy = y - center[1], oz = z - center[2];
        const a = dx * dx + dy * dy + dz * dz, b = dx * ox + dy * oy + dz * oz;
        meet((-b - Math.sqrt(b * b - a * (ox * ox + oy * oy + oz * oz - radius * radius))) / a);
      }
      depths[row * width + column] = nearest;
    }
    return { centers, depths: createTexture({ format: "r32f", width, height }, depths) };
  },
};
