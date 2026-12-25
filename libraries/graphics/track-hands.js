import { array, createPoints, input, instruments, literal, number, output, points, texture, ui, union, vector } from "@gemma/core";
import { path } from "./knots.js";
import { folder } from "./onnx-files.js";
import { polyline, together } from "./outlines.js";
import { board, gap, glass, hint, page, picture, rack, wide } from "./tracked-card.js";
import { modelOf, tracked } from "./tracked.js";

const model = modelOf({
  name: "Track Hands", what: "Finds hands with MediaPipe", by: "By Google", licence: "Apache 2.0 licence",
  file: {
    url: "https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full/resolve/74806d5014cdd5bd6ce94a80a0e4e93ae4cf2f9b/hand_landmarker.task",
    size: 7819105, sha256: "fbc2a30080c3c557093b5ddfc334698132eb341044ccee322ccf8bcf3607cde1", file: folder("models", "hand-landmarker-74806d5.task"),
  },
  async steps({ hand_detector: palm, hand_landmarks_detector: hand }) {
    const { hands } = await import("./tracked-hands.js");
    return hands(palm, hand);
  },
});

const joint = { position: vector(3) }, sides = ["Left", "Right"];
const joints = ["wrist", "thumb base", "thumb knuckle", "thumb joint", "thumb tip",
  ...["index", "middle", "ring", "little"].flatMap(finger => ["knuckle", "first joint", "second joint", "tip"].map(place => `${finger} ${place}`))];
const bones = [[0, 1, 2, 3, 4], [0, 5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16], [0, 17, 18, 19, 20], [5, 9, 13, 17]];
const picks = sides.flatMap(side => [`${side} hand`, ...joints.map(name => `${side} ${name}`)]);
const sideOf = ({ right }) => sides[right > 0.5 ? 1 : 0];

const height = 172, tall = glass.height + gap + height;
const back = [[72, 134], [92, 122], [107, 107], [118, 91], [125, 76], [90, 75], [97, 50], [101, 35], [103, 20], [72, 70], [73, 43], [73, 25.5], [73, 9.5], [54, 74], [50, 49], [48, 34], [45, 20], [38, 84], [31, 66], [25.5, 53.5], [20.5, 42]].map(([x, y]) => [x - 6, y + 3]);
const drawn = [back, back.map(([x, y]) => [wide - x, y])];

function placed({ places }, { width, height }) {
  return createPoints(joint, { position: Float64Array.from({ length: 3 * places.length }, (_, i) => {
    const n = places[Math.floor(i / 3)][i % 3];
    return [n - width / 2, height / 2 - n, n][i % 3];
  }) });
}

export async function find(context, from = model) {
  const { inputs: { image }, config: { picks }, report } = context, seen = await tracked(context, from);
  if (!seen) return null;
  const { width, height } = image.texture, flat = ([x, y]) => [x - width / 2, height / 2 - y], hands = seen.map(one => one && placed(one, image.texture));
  report({ sides: seen.map(one => one && sideOf(one)) });
  return {
    hands, bones: together(seen.flatMap(one => one ? bones.map(chain => polyline(chain.map(i => flat(one.places[i])))) : [])),
    ...Object.fromEntries(picks.map(name => {
      const i = seen.findIndex(one => one && name.startsWith(sideOf(one))), k = joints.indexOf(name.slice(name.indexOf(" ") + 1));
      return [name, i < 0 ? null : k < 0 ? hands[i] : flat(seen[i].places[k])];
    })),
  };
}

export function card(context, from = model) {
  const { ports, outputs, report, config: { picks } } = context, image = ports.image.value, files = from.missing();
  const mounted = panel => instruments.mount(panel, { image: glass.height / 2 }, { hands: glass.height / 2 - 11, bones: glass.height / 2 + 11 });
  const count = ui.number("count", { format: "integer", min: 1, max: 20, step: 1 });
  if (files.length) {
    const [panel, key] = page(tall, context, from, files);
    return [ui.column([mounted(panel), key], { gap }), count];
  }
  const seen = report?.sides ?? [], hands = outputs.hands ?? [];
  const figures = hands.flatMap((list, i) => list && seen[i] ? {
    list, tag: seen[i][0], lit: joints.flatMap((name, k) => picks.includes(`${seen[i]} ${name}`) && seen.indexOf(seen[i]) === i ? k : []),
  } : []);
  return [
    ui.column([
      mounted(picture(image, figures, bones, { fault: context.error ?? undefined })),
      board(height, sides.map((side, i) => ({
        at: drawn[i], names: joints.map(name => `${side} ${name}`), seen: seen.includes(side), picked: picks,
        title: { x: drawn[i][0][0], y: height - 9.5, words: side, name: `${side} hand` },
      })), bones),
      hint("Click a joint to give it a port"),
    ], { gap }),
    ...picks.length ? [ui.column(rack(picks, outputs), { gap: "tight" })] : [],
    count,
  ];
}

export default {
  name: "Track Hands", accent: "#ffd166",
  description: "Find the hands in a picture and follow their fingers. Click a joint to give it a port",
  tags: ["hand tracking", "finger", "fingers", "fingertip", "palm", "gesture", "pinch", "mediapipe", "tracking", "pose", "skeleton", "landmarks", "camera", "interactive", "touchless", "tracker"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 9.4V3.6a1.2 1.2 0 0 1 2.4 0V8M8.4 8V2.8a1.2 1.2 0 0 1 2.4 0V8M10.8 8.2V4a1.2 1.2 0 0 1 2.4 0v6.4c0 3.4-1.8 5.6-4.6 5.6-2.3 0-3.3-1-4.4-2.9L2.6 10.4c-.8-1.5 1-2.6 2-1.3L6 11"/>
  </svg>`,
  remembers: true,
  downloads: model.parts,
  config: { picks: [] },
  validate: { picks(list) { if (!Array.isArray(list) || !list.every(name => picks.includes(name)) || new Set(list).size < list.length) throw "Every joint is picked once"; } },
  inputs: { image: input(texture(), null, "The picture to look for hands in."), count: input(number(), 2, "How many hands to follow at the same time.") },
  outputs: ({ config }) => ({
    hands: output(array(union(points(joint, "joint"), literal(null))), "The 21 joints of every hand; a hand that is gone leaves its place empty."),
    bones: output(path(), "The lines between the joints, ready to paint."),
    ...Object.fromEntries(config.picks.map(name => [name, name.endsWith(" hand")
      ? output(points(joint, "joint"), "The 21 joints of this hand.") : output(vector(2), "Where this joint is in the picture.")])),
  }),
  labels: ({ config }) => ({ outputs: Object.fromEntries(config.picks.map(name => [name, name])) }),
  async execute(context) {
    return find(context);
  },
  actions: {
    toggle({ config: { picks }, used, data: name }) {
      if (!picks.includes(name)) return { picks: [...picks, name] };
      if (used.includes(name)) throw `Unplug ${name} first`;
      return { picks: picks.filter(other => other !== name) };
    },
  },
  display: context => card(context),
};
