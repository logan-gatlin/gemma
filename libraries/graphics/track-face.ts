import { type Picture, type Step, type Vector2 } from "@gemma/core";
import type { Pen } from "@gemma/ui";
import { internal } from "@gemma/core/internal.ts";
import type { Path } from "./knots.ts";
import { folder } from "./onnx-files.ts";
import { polyline, together } from "./outlines.ts";
import { wide, type Joints } from "./tracked-card.ts";
import { flat, modelOf, placed } from "./tracked.ts";
import { tracker } from "./tracked-node.ts";
import { skinOf } from "./tracked-skin.ts";

const model = modelOf({
  name: "Track Face", what: "MediaPipe", by: "By Google", licence: "Apache 2.0 licence",
  file: {
    resume: true, url: "https://huggingface.co/litert-community/MediaPipe-FaceLandmarker/resolve/cfb66f449dc5cb9f8dada3d52174d4cdae1c9ef1/face_landmarker.task",
    size: 3758596, sha256: "64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff", file: folder("models", "face-landmarker-cfb66f4.task"),
  },
  async steps({ face_detector: finder, face_landmarks_detector: points }) {
    const { faces } = await import("./tracked-face.ts");
    return faces(finder, points);
  },
});

type Faces = readonly (Joints | null)[] | null | undefined;
type Place = readonly [name: string, right: number, left: number, x: number, y: number];
const middle = wide / 2, cloth = "#21363a";
const single = [["Forehead", 10, 10, 0, 14], ["Between the eyes", 168, 168, 0, 96], ["Nose tip", 1, 1, 0, 168], ["Upper lip", 13, 13, 0, 212], ["Lower lip", 14, 14, 0, 236], ["Chin", 152, 152, 0, 274]] as const satisfies readonly Place[];
const pairs = [["pupil", 468, 473, 47, 120], ["inner eye corner", 133, 362, 18, 122], ["outer eye corner", 33, 263, 76, 118], ["upper eyelid", 159, 386, 47, 104], ["lower eyelid", 145, 374, 47, 136], ["inner brow", 107, 336, 21, 80],
  ["brow", 105, 334, 52, 67], ["outer brow", 70, 300, 84, 82], ["ear", 234, 454, 102, 128], ["cheek", 205, 425, 66, 180], ["mouth corner", 61, 291, 40, 218], ["jaw", 172, 397, 63, 240.5]] as const satisfies readonly Place[];
const places = [...single.map(([name, i, , x, y]) => ({ name, i, at: [middle + x, y] as Vector2 })),
  ...pairs.flatMap(([name, right, left, x, y]) => [{ name: "Left " + name, i: left, at: [middle + x, y] as Vector2 }, { name: "Right " + name, i: right, at: [middle - x, y] as Vector2 }])];
const spots = new Map(places.map(({ name, i }) => [name, i])), spotOf = (name: string) => spots.get(name) ?? 0;

const outlines = [
  [10, 338, 297, 332, 284, 251, 389, 356, 454, 323, 361, 288, 397, 365, 379, 378, 400, 377, 152, 148, 176, 149, 150, 136, 172, 58, 132, 93, 234, 127, 162, 21, 54, 103, 67, 109],
  [263, 466, 388, 387, 386, 385, 384, 398, 362, 382, 381, 380, 374, 373, 390, 249], [33, 7, 163, 144, 145, 153, 154, 155, 133, 173, 157, 158, 159, 160, 161, 246],
  [300, 293, 334, 296, 336, 285, 295, 282, 283, 276], [53, 52, 65, 55, 107, 66, 105, 63, 70, 46],
  [61, 146, 91, 181, 84, 17, 314, 405, 321, 375, 291, 409, 270, 269, 267, 0, 37, 39, 40, 185], [78, 191, 80, 81, 82, 13, 312, 311, 310, 415, 308, 324, 318, 402, 317, 14, 87, 178, 88, 95],
], closed = outlines.map(chain => [...chain, chain[0]]);

const oval = "M152 14C214 14 254 62 254 128C254 190 214 274 152 274C90 274 50 190 50 128C50 62 90 14 152 14Z";
const drawn = oval + "M170 122Q199 88 228 118Q199 152 170 122ZM134 122Q105 88 76 118Q105 152 134 122ZM173 80Q204 56 236 82M131 80Q100 56 68 82M132 170Q138 186 152 183Q166 186 172 170"
  + "M112 218C130 200 142 200 152 204C162 200 174 200 192 218C178 260 126 260 112 218ZM112 218Q152 206 192 218Q152 254 112 218Z";
function head(p: Pen) {
  for (const x of [48, 256]) p.circle(x, 134, 15, cloth);
  p.rect(112, 236, 80, 50, cloth);
  p.path(oval, cloth);
}

export type Row = {
  /** The picture to look for faces in. */
  image: Picture | null;
  /** How many faces to follow at the same time. */
  count: Step<1> | null;
};

type Result = {
  /** The 478 points of every face; a face that is gone leaves its place empty. */
  faces: readonly (Joints | null)[] | null;
  /** The outlines of the face, eyes, brows and lips, ready to paint. */
  outlines: Path | null;
  /** The skin of every face, open at the eyes and the mouth, to paint with a picture. */
  mesh: ReturnType<typeof skinOf> | null;
} & {
  /** Where this spot is in the picture. */
  [Name in typeof single[number][0] | `${"Left" | "Right"} ${typeof pairs[number][0]}`]: Vector2 | null;
};

export const face = (from = model) => tracker<Row, Result>(from, {
  name: "Track Face",
  description: "Find the faces in a picture and follow their features. Click a spot to give it a port",
  tags: ["face tracking", "head", "facial", "landmarks", "mouth", "lips", "eye", "eyes", "blink", "pupil", "gaze", "nose", "mask", "face filter", "face paint", "makeup", "mediapipe", "tracking", "camera", "webcam", "interactive", "tracker", "expression", "person", "people"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 1.8c3.6 0 5.8 2.6 5.8 6.2 0 4.2-2.6 8.2-5.8 8.2S3.2 12.2 3.2 8C3.2 4.4 5.4 1.8 9 1.8ZM6.5 7.2v.6M11.5 7.2v.6M6.6 11.6c1.4 1.3 3.4 1.3 4.8 0"/>
  </svg>`,
  count: 1,
  picks: places.map(({ name }) => name), pick: "spot", jacks: { faces: 1 / 6, outlines: 1 / 2, mesh: 5 / 6 }, height: 288, chains: closed,
  find: (seen, image) => ({
    faces: seen.map(one => one && placed(one.places, image)), mesh: skinOf(seen, image),
    outlines: together(seen.flatMap(one => one ? outlines.map(chain => polyline(chain.map(i => flat(one.places[i], image)), true)) : [])),
  }),
  place(name, seen, image) {
    const one = seen.find(Boolean);
    return one ? flat(one.places[spotOf(name)], image) : null;
  },
  figures({ faces }: { readonly faces?: Faces }, picked) {
    const first = faces?.findIndex(Boolean);
    return faces?.flatMap((list, i) => list ? { list, lit: i === first ? picked.map(spotOf) : [], ...faces.length > 1 && { tag: { text: String(i + 1), on: [10], below: -12 } } } : []) ?? [];
  },
  dolls: ({ faces }: { readonly faces?: Faces }) => [{ at: places.map(({ at }) => at), names: places.map(({ name }) => name), seen: !!faces?.some(Boolean), behind: head, lines: drawn }],
});

export default class TrackFace extends face() {
  static [internal] = { downloads: model.parts };
}
