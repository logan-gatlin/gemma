import type { Vector2 } from "../../libraries/core/index.ts";
import node, { card, find } from "../../libraries/graphics/track-hands.ts";
import type { Side } from "../../libraries/graphics/tracked-hands.ts";
import type { Model } from "../../libraries/graphics/tracked.ts";
import type { Steps } from "../../libraries/graphics/tracked-follow.ts";

interface Hand { readonly right: number; readonly flat: readonly Vector2[] }

const all: readonly Hand[] = [
  { right: 0, flat: [[454, 577], [511, 515], [548, 449], [570, 382], [579, 323], [457, 355], [457, 261], [456, 205], [448, 152], [390, 355], [367, 261], [349, 200], [333, 145], [332, 387], [293, 305], [271, 255], [247, 209], [286, 438], [244, 382], [213, 345], [184, 310]] },
  { right: 1, flat: [[865, 535], [808, 483], [769, 424], [744, 365], [731, 312], [845, 332], [839, 247], [836, 195], [839, 146], [907, 328], [921, 240], [932, 183], [943, 131], [962, 352], [975, 323], [978, 314], [970, 338], [1007, 395], [1023, 379], [1028, 372], [1017, 388]] },
];
const boxes = all.map(({ flat: [[x, y]] }) => ({ x, y, size: 400, turn: 0 })), which = (x: number) => boxes[0].x === x ? 0 : 1;
const steps: Steps<Side> = {
  search({ data, width }) {
    const [x, y] = all[0].flat[9], row = 4 * width * y;
    return data[row] === data[row + 4 * x] ? [] : boxes;
  },
  study(_, box) {
    const { right, flat } = all[which(box.x)];
    return { sure: 1, right, places: flat.map(([x, y]) => [x, y, 0]) };
  },
  next: ([[x]]) => boxes[which(x)],
  mend: () => ({}),
};
const here: Model<Side> = { name: "Track Hands", what: "MediaPipe", by: "By Google", licence: "Apache 2.0 licence", missing: () => [], parts: () => [], open: async () => steps };
const away: Model<Side> = { ...here, missing: () => [{ file: "hands", size: 123210416 }] };

export default {
  ...node,
  async execute(given: Parameters<typeof find>[0], last: Parameters<typeof find>[1]) {
    return find(given, last, here);
  },
  display: (given: Parameters<typeof card>[0], last: Parameters<typeof card>[1]) => card(given, last, given.image ? here : away),
};
