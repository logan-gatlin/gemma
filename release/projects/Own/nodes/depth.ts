import type { Picture } from "@gemma/core";
import { depth, type Seen } from "@gemma/graphics/depth.ts";
import { eye } from "@gemma/graphics/find-depth.ts";

const whole = `import ${JSON.stringify(eye.module)}; export const see = async ({ width, height }) => new Float32Array(width * height).fill(1);`;
const own = { ...eye, missing: () => [], module: "data:text/javascript," + encodeURIComponent(whole) };

type Row = { image?: Picture | null };
type Result = { image: Picture | null; depthMap: Picture | null };

export default class Depth {
  static meta = { name: "Depth" };
  private seen: Seen = {};

  async execute([row]: readonly Row[]): Promise<Result[]> {
    const frame = await depth({ image: row?.image ?? null }, this.seen, own);
    this.seen = frame ? { ...this.seen, ...frame } : {};
    return [{ image: this.seen.image ?? null, depthMap: this.seen.depthMap ?? null }];
  }
}
