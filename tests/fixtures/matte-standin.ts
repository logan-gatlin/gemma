import type { Models } from "../../libraries/graphics/matte-sources.ts";

export const models: Models = { needed: () => ({ name: "", missing: () => [], open: async () => true }), parts: () => [], module: new URL("./matte.js", import.meta.url).href };
