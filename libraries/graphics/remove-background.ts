import { all, type Picture, type Percent } from "@gemma/core";
import { internal, nodeError, reported } from "@gemma/core/internal.ts";
import { cutOut } from "./matte.ts";
import { face } from "./matte-face.ts";
import type { Progress } from "./model-card.ts";
import { models } from "./matte-sources.ts";

type Row = {
  /** The picture to cut the subject out of. */
  image: Picture | null;
  /** A rough picture of what to keep, white on black, instead of finding it by itself. */
  mask?: Picture | null;
  /** How wide a band along the edge is searched for fine detail, as a share of the longer side. */
  edgeWidth: Percent<0, 0.06> | null;
};

type Result = {
  /** The subject on a clear background. */
  image: Picture | null;
  /** White where the subject is, black elsewhere. */
  mask: Picture | null;
};

export default class RemoveBackground {
  static meta = {
    name: "Remove Background",
    accent: "#7fd6a4",
    description: "Cut the subject out of a picture, or what a rough mask marks. Asks once to download 947 MB of models",
    tags: ["cutout", "cut out", "matte", "mask", "alpha", "subject", "person", "hair", "transparent", "isolate", "segment", "photo", "picture",
      "refine edge", "fur", "feather", "matting", "trimap"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 5.6V2h3.6M12.4 2H16v3.6M16 12.4V16h-3.6M5.6 16H2v-3.6" stroke-width="1.4"/>
      <circle cx="9" cy="6.9" r="2.3" fill="currentColor"/><path d="M4.9 13.6c.4-2.4 2-3.6 4.1-3.6s3.7 1.2 4.1 3.6z" fill="currentColor"/>
    </svg>`,
  };
  static [internal] = { downloads: models.parts };
  get models() { return models; }
  edgeWidth: Percent<0, 0.06> = 0.015;

  async execute(given: readonly Row[]): Promise<Result[]> {
    const results = [];
    for (const row of given) results.push(await cutOut(row, this.models) ?? { image: null, mask: null });
    return results;
  }

  display(given: Row) {
    const { outputs, index } = all<RemoveBackground>();
    return face(given, { ...outputs[index], progress: reported().progress as Progress | null, error: nodeError() }, this.models);
  }
}
