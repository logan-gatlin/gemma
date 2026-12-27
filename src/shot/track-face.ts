import type { Vector2, Vector3 } from "../../libraries/core/index.ts";
import { face } from "../../libraries/graphics/track-face.ts";
import { layout } from "../../libraries/graphics/tracked-skin.ts";
import type { Model } from "../../libraries/graphics/tracked.ts";
import type { Steps } from "../../libraries/graphics/tracked-follow.ts";

const { cos, hypot, PI, sin } = Math, around = (n: number, i: number): Vector2 => [n * cos(i * PI / 2), n * sin(i * PI / 2)];
const flat = Array.from({ length: 468 }, (_, i): Vector3 => {
  const x = 236 * sin(2.6 * (layout[2 * i] - 0.5)), y = 660 * (0.469 - layout[2 * i + 1]) + 6;
  return [x, y, 250 - hypot(x, 0.6 * y)];
}), eyes = [-1, 1].flatMap(side => Array.from({ length: 5 }, (_, i): Vector3 => {
  const [x, y] = i ? around(15, i) : [0, 0];
  return [side * 95 + x, -98 + y, 190];
}));
const people = [[0, 1], [-290, 0.8], [290, 0.72]].map(([x, scale]) => [...flat, ...eyes].map(([u, v, z]): Vector3 => [640 + x + scale * u, 360 + scale * v, scale * z]));
const boxes = people.map(([[x]]) => ({ x, y: 360, size: 700, turn: 0 }));
const steps: Steps = {
  search: ({ data, width }) => boxes.filter(({ x, y }) => {
    const row = 4 * width * y;
    return data[row] !== data[row + 4 * Math.round(x)];
  }),
  study: (_, { x }) => ({ sure: 1, places: people[boxes.findIndex(box => box.x === x)] }),
  next: ([[x]]) => ({ x, y: 360, size: 700, turn: 0 }),
};
const here: Model = { name: "Track Face", what: "MediaPipe", by: "By Google", licence: "Apache 2.0 licence", missing: () => [], parts: () => [], open: async () => steps };
const away: Model = { ...here, missing: () => [{ file: "face", size: 119149907 }] };

const lost = (count: number | null) => count === 5, ready = face(here), waiting = face(away);

export default {
  ...ready,
  async execute(...given: Parameters<typeof ready.execute>) {
    if (lost(given[0].count)) throw "The connection failed. The models have to be downloaded once. Check the network and try again.";
    return ready.execute(...given);
  },
  display: (...given: Parameters<typeof ready.display>) => (given[0].image && !lost(given[0].count) ? ready : waiting).display(...given),
};
