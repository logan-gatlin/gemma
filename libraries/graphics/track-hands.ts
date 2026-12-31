import { type Picture, type Step, type Vector2 } from "@gemma/core";
import { internal } from "@gemma/core/internal.ts";
import type { Path } from "./knots.ts";
import { folder } from "./onnx-files.ts";
import { polyline, together } from "./outlines.ts";
import { wide, type Joints } from "./tracked-card.ts";
import { flat, modelOf, placed } from "./tracked.ts";
import { tracker } from "./tracked-node.ts";
import type { Side as Turned } from "./tracked-hands.ts";

const model = modelOf({
  name: "Track Hands", what: "MediaPipe", by: "By Google", licence: "Apache 2.0 licence",
  file: {
    resume: true, url: "https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full/resolve/74806d5014cdd5bd6ce94a80a0e4e93ae4cf2f9b/hand_landmarker.task",
    size: 7819105, sha256: "fbc2a30080c3c557093b5ddfc334698132eb341044ccee322ccf8bcf3607cde1", file: folder("models", "hand-landmarker-74806d5.task"),
  },
  async steps({ hand_detector: palm, hand_landmarks_detector: hand }) {
    const { hands } = await import("./tracked-hands.ts");
    return hands(palm, hand);
  },
});

type Side = typeof sides[number];
interface Known { readonly sides?: readonly (Side | undefined)[]; readonly hands?: readonly (Joints | undefined)[] }
const sides = ["Left", "Right"] as const;
const joints = ["wrist", "thumb base", "thumb knuckle", "thumb joint", "thumb tip",
  ...(["index", "middle", "ring", "little"] as const).flatMap(finger => (["knuckle", "first joint", "second joint", "tip"] as const).map(place => `${finger} ${place}` as const))] as const;
const bones = [[0, 1, 2, 3, 4], [0, 5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16], [0, 17, 18, 19, 20], [5, 9, 13, 17]];
const sideOf = ({ right }: Turned) => sides[right > 0.5 ? 1 : 0];

const back: Vector2[] = [[77, 152], [101, 138], [118, 120], [131, 102], [139, 84], [98, 84], [106, 56], [111, 38], [114, 20], [77, 78], [78, 49], [78, 30], [78, 12], [56, 83], [51, 55], [48, 37], [44, 20], [37, 94], [29, 74], [22, 58], [15, 42]];
const drawn = [back, back.map(([x, y]): Vector2 => [wide - x, y])];

export type Row = {
  /** The picture to look for hands in. */
  image: Picture;
  /** How many hands to follow at the same time. */
  count: Step<1>;
};

export type Result = {
  /** The 21 joints of every hand; a hand that is gone leaves its place empty. */
  hands: readonly (Joints | undefined)[];
  /** The lines between the joints, ready to paint. */
  bones: Path;
} & {
  /** Where this joint is in the picture. */
  [Name in `${Side} ${typeof joints[number]}`]: Vector2 | undefined;
} & {
  /** The 21 joints of this hand. */
  [Name in `${Side} hand`]: Joints | undefined;
};

export const hands = (from = model) => tracker<Row, Result, Turned>(from, {
  name: "Track Hands",
  description: "Find the hands in a picture and follow their fingers. Click a joint to give it a port",
  tags: ["hand tracking", "finger", "fingers", "fingertip", "palm", "gesture", "pinch", "mediapipe", "tracking", "pose", "skeleton", "landmarks", "camera", "interactive", "touchless", "tracker"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 9.4V3.6a1.2 1.2 0 0 1 2.4 0V8M8.4 8V2.8a1.2 1.2 0 0 1 2.4 0V8M10.8 8.2V4a1.2 1.2 0 0 1 2.4 0v6.4c0 3.4-1.8 5.6-4.6 5.6-2.3 0-3.3-1-4.4-2.9L2.6 10.4c-.8-1.5 1-2.6 2-1.3L6 11"/>
  </svg>`,
  count: 2,
  picks: sides.flatMap(side => [`${side} hand`, ...joints.map(name => `${side} ${name}`)]), jacks: { hands: 1 / 3, bones: 2 / 3 }, height: 198, chains: bones,
  find: (seen, image) => ({
    hands: seen.map(one => one ? placed(one.places, image) : undefined),
    bones: together(seen.flatMap(one => one ? bones.map(chain => polyline(chain.map(i => flat(one.places[i], image)))) : [])),
  }),
  place(name, seen, image) {
    const one = seen.find(one => one && name.startsWith(sideOf(one))), finger = name.slice(name.indexOf(" ") + 1), i = joints.findIndex(joint => joint === finger);
    return !one ? undefined : i < 0 ? placed(one.places, image) : flat(one.places[i], image);
  },
  details: ({ hands }: Known, tracked) => ({ hands, sides: hands?.map((hand, i) => hand && tracked[i] && sideOf(tracked[i])) }),
  figures: ({ hands, sides: seen = [] }: Known, picked) => hands?.flatMap((list, i) => {
    const side = seen[i];
    if (!list || !side) return [];
    const lit = joints.flatMap((name, k) => picked.includes(`${side} ${name}`) && seen.indexOf(side) === i ? k : []);
    return { list, lit, tag: { text: side[0], on: [0], below: 12 } };
  }) ?? [],
  dolls: ({ sides: seen = [] }: Known) => sides.map((side, i) => ({
    at: drawn[i], names: joints.map(name => `${side} ${name}`), seen: seen.includes(side), key: { name: `${side} hand`, text: side, x: drawn[i][0][0] },
  })),
});

export default class TrackHands extends hands() {
  static [internal] = { downloads: model.parts };
}
