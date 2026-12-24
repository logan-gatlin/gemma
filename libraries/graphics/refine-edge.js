import { input, number, texture } from "@gemma/core";
import { cutOut } from "./matte.js";
import { face } from "./matte-face.js";
import { models } from "./matte-sources.js";

export default {
  name: "Refine Edge", accent: "#7fd6a4",
  description: "Cut a picture with a rough mask, or a cutout you corrected. Asks once to download 502 MB",
  tags: ["cutout", "cut out", "matte", "mask", "alpha", "hair", "fur", "feather", "transparent", "matting", "trimap", "photo", "picture"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 15.2C3.2 8.4 6.6 4.6 12 4.2V15.2z" fill="currentColor" stroke="none"/>
    <path d="M12.4 4.4 16 2.4M12.4 7.4l3.6-1M12.4 10.4l3.6.2M12.4 13.2l3.6 1.4" stroke-width="1.4"/>
  </svg>`,
  config: { start: 0 },
  inputs: { image: texture(), mask: texture(), edge: input(number(), 100) },
  labels: { inputs: { edge: "Edge width" } },
  outputs: { image: texture(), mask: texture() },
  stateful: true,
  async execute(context) {
    return cutOut(context, models);
  },
  display: context => face(context, models),
};
