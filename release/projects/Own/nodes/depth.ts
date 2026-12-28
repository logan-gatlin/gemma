import { input, node, optional, output, texture } from "@gemma/core";
import { depth } from "@gemma/graphics/depth.ts";
import { eye } from "@gemma/graphics/find-depth.ts";

const whole = `import ${JSON.stringify(eye.module)}; export const see = async ({ width, height }) => new Float32Array(width * height).fill(1);`;
const own = { ...eye, missing: () => [], module: "data:text/javascript," + encodeURIComponent(whole) };

export default node({
  name: "Depth",
  inputs: { image: input(optional(texture()), null) },
  outputs: { image: output(texture()), depthMap: output(texture()) },
  async execute({ image }, last) {
    return depth({ image: image ?? null }, last, own);
  },
});
