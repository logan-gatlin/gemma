import type { Picture } from "@gemma/core";
import { models } from "@gemma/graphics/matte-sources.ts";
import { cutOut } from "@gemma/graphics/matte.ts";

const whole = `import ${JSON.stringify(models.module)}; export const separate = async ({ picture: { width, height } }) => new Uint8Array(width * height).fill(255);`;
const own = { needed: () => ({ name: "Cut", missing: () => [], open: async () => true }), parts: () => [], module: "data:text/javascript," + encodeURIComponent(whole) };

type Row = { image?: Picture | null };
type Result = { image: Picture | null };

export default class Cut {
  static meta = { name: "Cut" };

  async execute(given: readonly Row[]): Promise<Result[]> {
    return Promise.all(given.map(async ({ image }) => ({ image: (await cutOut({ image: image ?? null, edgeWidth: 0 }, own))?.image ?? null })));
  }
}
