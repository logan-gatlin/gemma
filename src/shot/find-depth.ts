import node, { eye } from "../../libraries/graphics/find-depth.ts";
import type { Eye } from "../../libraries/graphics/depth.ts";
import { face, looked } from "../../libraries/graphics/depth-face.ts";

const words = "The connection failed. The models have to be downloaded once. Check the network and try again.";
const here: Eye = { ...eye, missing: () => [], parts: () => [], module: new URL("./depth-scene.ts", import.meta.url).href };
const away: Eye = { ...here, missing: () => [{ file: "depth", size: 165033753 }] };
type Given = Parameters<typeof face>[0];
type Last = Parameters<typeof face>[1];
const lost = ({ image }: Given) => image?.width === 320;

export default {
  ...node,
  async execute({ image, view }: Given, last: Last) {
    if (lost({ image, view })) throw words;
    return looked({ image, view }, last, here);
  },
  display: (given: Given, last: Last) => face(given, last, (given.image || !given.view[0]) && !lost(given) ? here : away),
};
