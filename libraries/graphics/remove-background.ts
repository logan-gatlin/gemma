import { input, node, number, output, texture, optional } from "@gemma/core";
import { cutOut, widest } from "./matte.ts";
import { face } from "./matte-face.ts";
import { models } from "./matte-sources.ts";
import type { Progress } from "./model-card.ts";

export default node({
  name: "Remove Background", accent: "#7fd6a4",
  description: "Cut the subject out of a picture, or what a rough mask marks. Asks once to download 947 MB of models",
  tags: ["cutout", "cut out", "matte", "mask", "alpha", "subject", "person", "hair", "transparent", "isolate", "segment", "photo", "picture",
    "refine edge", "fur", "feather", "matting", "trimap"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5.6V2h3.6M12.4 2H16v3.6M16 12.4V16h-3.6M5.6 16H2v-3.6" stroke-width="1.4"/>
    <circle cx="9" cy="6.9" r="2.3" fill="currentColor"/><path d="M4.9 13.6c.4-2.4 2-3.6 4.1-3.6s3.7 1.2 4.1 3.6z" fill="currentColor"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to cut the subject out of."),
    mask: input(optional(texture()), null, "A rough picture of what to keep, white on black, instead of finding it by itself."),
    edgeWidth: input(number({ min: 0, max: widest, unit: "%" }), 0.015, "How wide a band along the edge is searched for fine detail, as a share of the longer side."),
  },
  outputs: {
    image: output(texture(), "The subject on a clear background."),
    mask: output(texture(), "White where the subject is, black elsewhere."),
  },
  types: {} as { report: Progress | null },
  downloads: models.parts,
  async execute(context) {
    return cutOut(context, models);
  },
  display: context => face(context, models),
});
