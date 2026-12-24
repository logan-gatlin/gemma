import { cutOut } from "../../libraries/graphics/matte.js";
import { face } from "../../libraries/graphics/matte-face.js";

const models = { missing: () => [], module: new URL("./matte.js", import.meta.url).href };

export const standin = node => ({
  ...node,
  async execute(context) {
    return cutOut(context, models);
  },
  display: context => face(context, models),
});
