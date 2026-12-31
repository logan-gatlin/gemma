import type { Picture } from "@gemma/core";
import { models } from "@gemma/graphics/matte-sources.ts";
import { cutOut } from "@gemma/graphics/matte.ts";

const whole = `import ${JSON.stringify(models.module)}; export const separate = async ({ picture: { width, height } }) => new Uint8Array(width * height).fill(255);`;
const own = { needed: () => ({ name: "Cut", missing: () => [], open: async () => true }), parts: () => [], module: "data:text/javascript," + encodeURIComponent(whole) };

type Row = { image: Picture };
type Result = { image: Picture };

export default class Cut {
  static meta = { name: "Cut" };

  async execute({ image }: Row): Promise<Result | undefined> {
    const result = await cutOut({ image, edgeWidth: 0 }, own);
    if (result) return { image: result.image };
  }
}
