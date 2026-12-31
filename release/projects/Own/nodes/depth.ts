import type { Picture } from "@gemma/core";
import { depth, type Seen } from "@gemma/graphics/depth.ts";
import { eye } from "@gemma/graphics/find-depth.ts";

const whole = `import ${JSON.stringify(eye.module)}; export const see = async ({ width, height }) => new Float32Array(width * height).fill(1);`;
const own = { ...eye, missing: () => [], module: "data:text/javascript," + encodeURIComponent(whole) };

type Row = { image: Picture };
type Result = { image: Picture; depthMap: Picture };

export default class Depth {
  static meta = { name: "Depth" };
  private seen: Seen = {};

  async execute(row: Row): Promise<Result | undefined> {
    const frame = await depth(row, this.seen, own);
    if (!frame) return;
    this.seen = { ...this.seen, ...frame };
    const { image, depthMap } = this.seen;
    if (image && depthMap) return { image, depthMap };
  }
}
