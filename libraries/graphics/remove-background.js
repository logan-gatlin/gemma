import { input, number, role, texture } from "@gemma/core";
import { cutOut } from "./matte.js";
import { face } from "./matte-face.js";
import { models } from "./matte-sources.js";

export default {
  name: "Remove Background", accent: "#7fd6a4",
  description: "Cut the subject out of a picture, or what a rough mask marks. Asks once to download 947 MB of models",
  tags: ["cutout", "cut out", "matte", "mask", "alpha", "subject", "person", "hair", "transparent", "isolate", "segment", "photo", "picture",
    "refine edge", "fur", "feather", "matting", "trimap"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5.6V2h3.6M12.4 2H16v3.6M16 12.4V16h-3.6M5.6 16H2v-3.6" stroke-width="1.4"/>
    <circle cx="9" cy="6.9" r="2.3" fill="currentColor"/><path d="M4.9 13.6c.4-2.4 2-3.6 4.1-3.6s3.7 1.2 4.1 3.6z" fill="currentColor"/>
  </svg>`,
  inputs: { image: texture(), mask: role("optional", texture()), edge: input(number(), 1) },
  labels: { inputs: { edge: "Edge width" } },
  outputs: { image: texture(), mask: texture() },
  async execute(context) {
    return cutOut(context, models);
  },
  display: context => face(context, models),
};
