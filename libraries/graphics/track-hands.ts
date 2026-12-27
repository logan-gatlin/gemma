import { array, choice, input, number, output, points, setting, texture, vector, type Numbers, type Size, type Vector2, type Vector3 } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { fromRecord } from "./pass.ts";
import { dense, node } from "@gemma/core/internal.ts";
import { path } from "./knots.ts";
import { folder } from "./onnx-files.ts";
import { polyline, together } from "./outlines.ts";
import { board, glass, picture, strip, type Joints } from "./tracked-card.ts";
import { modelOf, tracked, type Followed, type Tracking } from "./tracked.ts";
import { work, type Working } from "./model-card.ts";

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
interface Finding extends Tracking { readonly picks: readonly string[] }
interface Known extends Working { readonly sides?: readonly (Side | null)[]; readonly hands?: readonly (Joints | null)[] | null }
const joint = { position: vector(3) }, sides = ["Left", "Right"] as const;
const joints = ["wrist", "thumb base", "thumb knuckle", "thumb joint", "thumb tip",
  ...["index", "middle", "ring", "little"].flatMap(finger => ["knuckle", "first joint", "second joint", "tip"].map(place => `${finger} ${place}`))];
const bones = [[0, 1, 2, 3, 4], [0, 5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16], [0, 17, 18, 19, 20], [5, 9, 13, 17]];
const picks = sides.flatMap(side => [`${side} hand`, ...joints.map(name => `${side} ${name}`)]);
const sideOf = ({ right }: { readonly right: number }) => sides[right > 0.5 ? 1 : 0];

function placed({ places }: { readonly places: readonly Vector3[] }, { width, height }: Size) {
  return fromRecord(points(joint), { length: places.length, position: Float64Array.from({ length: 3 * places.length }, (_, i) => {
    const n = places[Math.floor(i / 3)][i % 3];
    return [n - width / 2, height / 2 - n, n][i % 3];
  }) });
}

export async function find(given: Finding, last: Followed, from = model) {
  const { image, picks } = given, found = await tracked(given, last, from);
  if (!found || !image) return null;
  const { state, seen } = found, { width, height } = image, flat = ([x, y]: Numbers): Vector2 => [x - width / 2, height / 2 - y], hands = seen.map(one => one && placed(one, image));
  return {
    state, sides: seen.map(one => one && sideOf(one)), hands, bones: together(seen.flatMap(one => one ? bones.map(chain => polyline(chain.map(i => flat(one.places[i])))) : [])),
    ...Object.fromEntries(picks.map(name => {
      const i = seen.findIndex(one => one && name.startsWith(sideOf(one))), one = seen[i], k = joints.indexOf(name.slice(name.indexOf(" ") + 1));
      return [name, !one ? null : k < 0 ? hands[i] : flat(one.places[k])];
    })),
  };
}

export function card({ image, picks }: Tracking & { readonly picks: readonly (string | null)[] }, last: Known, from = model) {
  const files = from.missing(), picked = dense(picks), seen = last.sides ?? [];
  const hands = sides.map(side => ({ side, names: joints.map(name => `${side} ${name}`), seen: seen.includes(side) }));
  const figures = last.hands?.flatMap((list, i) => {
    const side = seen[i];
    if (!list || !side) return [];
    const lit = joints.flatMap((name, k) => picked.includes(`${side} ${name}`) && seen.indexOf(side) === i ? k : []);
    return { list, tag: side[0], lit };
  }) ?? [];
  const view = files.length ? work(glass.width, glass.height, from, files, last) : picture(last.error ? null : image, figures, bones);
  return plate(
    view.ports({ input: "image" }).ports({ output: "hands", at: 1 / 3 }).ports({ output: "bones", at: 2 / 3 }),
    board(hands, bones, picked), field("count", { min: 1, max: 20 }),
    ...picked.map(name => strip(name, last[name], picked)),
  );
}

export default node({
  name: "Track Hands", accent: "#ffd166",
  description: "Find the hands in a picture and follow their fingers. Click a joint to give it a port",
  tags: ["hand tracking", "finger", "fingers", "fingertip", "palm", "gesture", "pinch", "mediapipe", "tracking", "pose", "skeleton", "landmarks", "camera", "interactive", "touchless", "tracker"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 9.4V3.6a1.2 1.2 0 0 1 2.4 0V8M8.4 8V2.8a1.2 1.2 0 0 1 2.4 0V8M10.8 8.2V4a1.2 1.2 0 0 1 2.4 0v6.4c0 3.4-1.8 5.6-4.6 5.6-2.3 0-3.3-1-4.4-2.9L2.6 10.4c-.8-1.5 1-2.6 2-1.3L6 11"/>
  </svg>`,
  downloads: model.parts,
  settings: {
    picks: setting(array(choice(...picks)), [], "", { check(list) { if (new Set(list).size < list.length) throw "Every joint is picked once"; } }),
  },
  inputs: { image: input(texture(), null, "The picture to look for hands in."), count: input(number({ step: 1 }), 2, "How many hands to follow at the same time.") },
  outputs: ({ picks }) => ({
    hands: output(array(points(joint, "joint")), "The 21 joints of every hand; a hand that is gone leaves its place empty."),
    bones: output(path(), "The lines between the joints, ready to paint."),
    ...Object.fromEntries(picks.map(name => [name, name.endsWith(" hand")
      ? output(points(joint, "joint"), "The 21 joints of this hand.", { label: name }) : output(vector(2), "Where this joint is in the picture.", { label: name })])),
  }),
  async execute(given, last) {
    return find({ ...given, picks: dense(given.picks) }, last);
  },
  display: (given, last) => card(given, last),
});
