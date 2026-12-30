import { nodeError } from "@gemma/core/internal.ts";
import { face } from "../../libraries/graphics/depth-face.ts";
import FindDepth, { eye } from "../../libraries/graphics/find-depth.ts";
import type { Eye } from "../../libraries/graphics/depth.ts";

const words = "The connection failed. The models have to be downloaded once. Check the network and try again.";
const here: Eye = { ...eye, missing: () => [], parts: () => [], module: new URL("./depth-scene.ts", import.meta.url).href };
const away: Eye = { ...here, missing: () => [{ file: "depth", size: 165033753 }] };
export default class extends FindDepth {
  model() { return here; }

  display(given: Parameters<FindDepth["execute"]>[0][number]) {
    const { image } = given;
    if ((image || !this.view[0]) && image?.width !== 320) return super.display(given);
    return face({ image, view: this.view }, { error: nodeError() }, away, view => { this.view = view; });
  }

  async execute(given: Parameters<FindDepth["execute"]>[0]) {
    if (given.some(({ image }) => image?.width === 320)) throw words;
    return super.execute(given);
  }
}
