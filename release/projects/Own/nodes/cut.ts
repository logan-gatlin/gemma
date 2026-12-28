import { input, node, optional, output, texture } from "@gemma/core";
import { models } from "@gemma/graphics/matte-sources.ts";
import { cutOut } from "@gemma/graphics/matte.ts";

const whole = `import ${JSON.stringify(models.module)}; export const separate = async ({ picture: { width, height } }) => new Uint8Array(width * height).fill(255);`;
const there = { name: "", missing: () => [], open: async () => {} };
const own = { needed: () => there, parts: () => [], module: "data:text/javascript," + encodeURIComponent(whole) };

export default node({
  name: "Cut",
  inputs: { image: input(optional(texture()), null) },
  outputs: { image: output(texture()) },
  async execute({ image }) {
    return { image: (await cutOut({ image: image ?? null, edgeWidth: 0 }, own))?.image ?? null };
  },
});
