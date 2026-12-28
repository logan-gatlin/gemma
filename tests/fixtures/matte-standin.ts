import { cutOut } from "../../libraries/graphics/matte.ts";
import { face } from "../../libraries/graphics/matte-face.ts";
import type { Models } from "../../libraries/graphics/matte-sources.ts";

const models: Models = { needed: () => ({ name: "", missing: () => [], open: async () => true }), parts: () => [], module: new URL("./matte.js", import.meta.url).href };

export const standin = <T extends object>(node: T) => ({
  ...node,
  async execute(given: Parameters<typeof cutOut>[0]) {
    return cutOut(given, models);
  },
  display: (context: Parameters<typeof face>[0], last: Parameters<typeof face>[1]) => face(context, last, models),
});
