import type { see as look } from "../../libraries/graphics/depth-model.ts";

const balls = [[-1.5, 1, 3, 1], [0.75, 0.55, 0.4, 0.55], [2.9, 1.4, 6, 1.4], [-4.2, 1.1, 8, 1.1]];

export const see: typeof look = async ({ width, height }) => Float32Array.from({ length: width * height }, (_, i) => {
  const x = (i % width + 0.5 - width / 2) / height, y = (height / 2 - Math.floor(i / width) - 0.5) / height - 0.12, long = Math.hypot(x, y, 1.1);
  let far = y < 0 ? Math.min(16, -1.7 / y * 1.1) : 16;
  for (const [u, v, w, r] of balls) {
    const from = [-u, 1.7 - v, -4 - w], along = (from[0] * x + from[1] * y + from[2] * 1.1) / long, rest = along * along - (from[0] ** 2 + from[1] ** 2 + from[2] ** 2 - r * r);
    if (rest > 0) far = Math.min(far, (-along - Math.sqrt(rest)) / long * 1.1);
  }
  return 10 / far;
});
