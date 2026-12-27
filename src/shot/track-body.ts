import type { Vector2 } from "../../libraries/core/index.ts";
import node, { card, find, type Whole } from "../../libraries/graphics/track-body.ts";
import type { Model } from "../../libraries/graphics/tracked.ts";
import type { Steps } from "../../libraries/graphics/tracked-follow.ts";

const flat: readonly Vector2[] = [[640, 190], [650, 178], [657, 176], [664, 177], [630, 178], [623, 176], [616, 177], [682, 184], [598, 184], [654, 214], [626, 214], [716, 284], [564, 284], [806, 250], [522, 380], [828, 140], [500, 474], [846, 106], [488, 508], [832, 96], [500, 516], [812, 114], [514, 504], [684, 476], [596, 476], [700, 584], [584, 584], [712, 674], [572, 674], [704, 696], [580, 696], [742, 700], [542, 700]];
const people = [[0, 1], [-290, 0.94], [310, 0.86]].map(([x, scale]) => flat.map(([u, v]): Vector2 => [640 + x + scale * (u - 640), 700 + scale * (v - 700)]));
const boxes = people.map(([[x, y]]) => ({ x, y, size: 700, turn: 0 })), level = new Uint8Array(65536);
const steps: Steps<Whole> = {
  search: ({ data, width }) => boxes.filter(({ x, y }) => {
    const row = 4 * width * Math.round(y);
    return data[row] !== data[row + 4 * Math.round(x)];
  }),
  study: (_, box) => ({ sure: 1, cut: { level, box }, places: people[boxes.findIndex(({ x }) => x === box.x)].map(([x, y]) => [x, y, 0]) }),
  next: ([[x, y]]) => ({ x, y, size: 700, turn: 0 }),
};
const here: Model<Whole> = { name: "Track Body", what: "MediaPipe", by: "By Google", licence: "Apache 2.0 licence", missing: () => [], parts: () => [], open: async () => steps };
const away: Model<Whole> = { ...here, missing: () => [{ file: "body", size: 124789509 }] };

const lost = (count: number | null) => count === 5;

export default {
  ...node,
  async execute(given: Parameters<typeof find>[0], last: Parameters<typeof find>[1]) {
    if (lost(given.count)) throw "The connection failed. The models have to be downloaded once. Check the network and try again.";
    return find(given, last, here);
  },
  display: (given: Parameters<typeof card>[0], last: Parameters<typeof card>[1]) => card(given, last, given.image && !lost(given.count) ? here : away),
};
