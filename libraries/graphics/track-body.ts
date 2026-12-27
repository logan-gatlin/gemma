import { array, choice, gp, input, number, output, points, setting, texture, vector, type Vector2 } from "@gemma/core";
import { field, plate, type Pen } from "@gemma/ui";
import { dense, node } from "@gemma/core/internal.ts";
import { path } from "./knots.ts";
import { folder } from "./onnx-files.ts";
import { polyline, together } from "./outlines.ts";
import { board, glass, picture, strip, wide, type Joints } from "./tracked-card.ts";
import { flat, joint, modelOf, placed, tracked, type Followed, type Tracking } from "./tracked.ts";
import { work, type Working } from "./model-card.ts";
import { covered, foreseen, type Cut } from "./tracked-cut.ts";

const model = modelOf({
  name: "Track Body", what: "MediaPipe", by: "By Google", licence: "Apache 2.0 licence",
  file: {
    resume: true, url: "https://huggingface.co/litert-community/MediaPipe-PoseLandmarker-Full/resolve/e356612f3ba14ec42a14f14d0d7d0a14d450de59/pose_landmarker_full.task",
    size: 9398198, sha256: "4eaa5eb7a98365221087693fcc286334cf0858e2eb6e15b506aa4a7ecdcec4ad", file: folder("models", "pose-landmarker-full-e356612.task"),
  },
  async steps({ pose_detector: finder, pose_landmarks_detector: joints }) {
    const { bodies } = await import("./tracked-body.ts");
    return bodies(finder, joints);
  },
});

interface Finding extends Tracking { readonly picks: readonly string[] }
interface Known extends Working { readonly bodies?: readonly (Joints | null)[] | null }
export interface Whole { readonly cut: Cut }
const pairs = ["shoulder", "elbow", "wrist", "little finger", "index finger", "thumb", "hip", "knee", "ankle", "heel", "toes"].flatMap(name => [`Left ${name}`, `Right ${name}`]);
const joints = ["Nose", null, "Left eye", null, null, "Right eye", null, "Left ear", "Right ear", "Left mouth corner", "Right mouth corner", ...pairs], picks = joints.filter(name => name !== null);
const bones = [[7, 3, 2, 1, 0, 4, 5, 6, 8], [9, 10], [11, 12, 24, 23, 11], ...[0, 1].flatMap(side => [[11, 13, 15, 17, 19, 15, 21], [23, 25, 27, 29, 31, 27]].map(chain => chain.map(i => i + side)))];
const half = [[42, 88], [66, 122], [90, 156], [114, 164], [106, 184], [84, 180], [24, 158], [29, 202], [33, 242], [24, 259], [50, 261]], middle = wide / 2;
const cloth = "#21363a", limbs: readonly (readonly [number, readonly number[]])[] = [[22, [11, 13, 15]], [30, [23, 25, 27]], [20, [27, 29, 31, 27]], [18, [15, 17, 19, 15, 21]]];
const drawn = [[0, 38], [6, 32], [14, 26], [23, 28], [-6, 32], [-14, 26], [-23, 28], [33, 34], [-33, 34], [10, 56], [-10, 56], ...half.flatMap(([x, y]) => [[x, y], [-x, y]])].map(([x, y]): Vector2 => [middle + x, y + 9]);

function mannequin(p: Pen) {
  p.circle(middle, 47, 38, cloth);
  p.path(gp.trail([[middle, 70], [middle, 100]]), { stroke: cloth, width: 24 });
  p.path(gp.trail([11, 12, 24, 23, 11].map(i => drawn[i])), { fill: cloth, stroke: cloth, width: 28 });
  for (const [width, chain] of limbs) for (const side of [0, 1]) p.path(gp.trail(chain.map(i => drawn[i + side])), { stroke: cloth, width });
}

export async function find(given: Finding, last: Followed<Whole>, from = model) {
  const { image, picks } = given, found = await tracked(given, last, from);
  foreseen();
  if (!found || !image) return null;
  const { state, seen } = found, one = seen.find(Boolean), there = seen.filter(one => one !== null);
  return {
    state, bodies: seen.map(one => one && placed(one.places.slice(0, joints.length), image)), mask: covered(there, image),
    bones: together(there.flatMap(({ places }) => bones.map(chain => polyline(chain.map(i => flat(places[i], image)))))),
    ...Object.fromEntries(picks.map(name => [name, one ? flat(one.places[joints.indexOf(name)], image) : null])),
  };
}

export function card({ image, picks }: Tracking & { readonly picks: readonly (string | null)[] }, last: Known, from = model) {
  const files = from.missing(), picked = dense(picks), all = last.bodies ?? [], first = all.findIndex(Boolean);
  const figures = all.flatMap((list, i) => list ? {
    list, lit: i === first ? picked.map(name => joints.indexOf(name)) : [], ...all.length > 1 && { tag: { text: String(i + 1), on: [11, 12, 23, 24], below: 0 } },
  } : []);
  const view = files.length ? work(glass.width, glass.height, from, files, last) : picture(last.error ? null : image, figures, bones);
  return plate(
    view.ports({ input: "image" }).ports({ output: "bodies", at: 1 / 6 }).ports({ output: "bones", at: 1 / 2 }).ports({ output: "mask", at: 5 / 6 }),
    board(288, [{ at: drawn, names: joints, seen: first >= 0, behind: mannequin }], bones, picked), field("count", { min: 1, max: 20 }),
    ...picked.map(name => strip(name, last[name], picked)),
  );
}

export default node({
  name: "Track Body", accent: "#ffd166",
  description: "Find the people in a picture, follow their joints and mask them. Click a joint to give it a port",
  tags: ["body tracking", "person", "people", "skeleton", "pose", "human", "figure", "arm", "leg", "head", "wrist", "dancer", "silhouette", "cut out", "segmentation", "mask", "mediapipe", "tracking", "landmarks", "camera", "interactive", "gesture", "tracker", "kinect"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="3.6" r="1.9"/><path d="M2.6 3.4 5 7.6h8l2.4 3.2M9 7.6v4.2M5.6 16.4 9 11.8l3.4 4.6"/>
  </svg>`,
  downloads: model.parts,
  settings: {
    picks: setting(array(choice(...picks)), [], "", { check(list) { if (new Set(list).size < list.length) throw "Every joint is picked once"; } }),
  },
  inputs: { image: input(texture(), null, "The picture to look for people in."), count: input(number({ step: 1 }), 1, "How many people to follow at the same time.") },
  outputs: ({ picks }) => ({
    bodies: output(array(points(joint, "joint")), "The 33 joints of every person; a person who is gone leaves their place empty."),
    bones: output(path(), "The lines between the joints, ready to paint."),
    mask: output(texture(), "White where a person is and black elsewhere."),
    ...Object.fromEntries(picks.map(name => [name, output(vector(2), "Where this joint is in the picture.", { label: name })])),
  }),
  async execute(given, last) {
    return find({ ...given, picks: dense(given.picks) }, last);
  },
  display: (given, last) => card(given, last),
});
