import { all, signal, warn, type Picture } from "@gemma/core";
import { internal, nodeError, reported } from "@gemma/core/internal.ts";
import { depth, eyeOf, type Seen } from "./depth.ts";
import { file } from "./depth-model.ts";
import { face, home } from "./depth-face.ts";

export const eye = eyeOf({
  name: "Find Depth", file, what: "Depth Anything V2 Small", by: "By Lihe Yang and others", licence: "Apache 2.0 licence", module: new URL("./depth-model.ts", import.meta.url).href,
});

type Row = {
  /** The picture to look into. */
  image: Picture | null;
};

type Result = {
  /** The picture this map belongs to. */
  image: Picture | null;
  /** The guessed distance of each pixel, not in real units: 500 is the nearest part and 5000 the farthest. */
  depthMap: Picture | null;
};

export default class FindDepth {
  static meta = {
    name: "Find Depth",
    description: "Find what is near and what is far in any picture",
    tags: ["depth map", "depth camera", "distance", "3d", "relief", "z depth", "depth estimation", "monocular", "kinect", "near", "far", "fog", "camera", "video", "photo", "parallax", "depth anything"],
    accent: "#7fd3ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M7.4 2h8.6v6.4" stroke-opacity=".45"/><path d="M4.7 4.7h8.6v6.6" stroke-opacity=".7"/><rect x="2" y="7.4" width="8.6" height="8.6" fill="currentColor"/>
    </svg>`,
  };
  static [internal] = { downloads: eye.parts };
  view = home;
  private frames: Seen[] = [];
  batch = 0;

  model() { return eye; }

  async execute(given: readonly Row[]): Promise<Result[]> {
    const batch = ++this.batch, active = signal(), frames = this.frames;
    const answers = await Promise.allSettled(given.map(({ image }, i) =>
      depth({ image }, frames[i] ?? {}, this.model())));
    if (active.aborted || batch !== this.batch) return [];
    this.frames = answers.map((answer, i) => {
      if (answer.status === "rejected") {
        warn(`Item ${i + 1}: ${answer.reason}`);
        return {};
      }
      return answer.value ? { ...frames[i], ...answer.value } : {};
    });
    return this.frames.map(({ image, depthMap }) => ({ image: image ?? null, depthMap: depthMap ?? null }));
  }

  display({ image }: Row) {
    const frame = this.frames[all<FindDepth>().index];
    return face({ image, view: this.view }, { ...frame, ...reported(), error: nodeError() }, this.model(), view => { this.view = view; });
  }
}
