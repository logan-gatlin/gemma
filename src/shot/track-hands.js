import node, { card, find } from "../../libraries/graphics/track-hands.js";

const all = [
  { right: 0, flat: [[454, 577], [511, 515], [548, 449], [570, 382], [579, 323], [457, 355], [457, 261], [456, 205], [448, 152], [390, 355], [367, 261], [349, 200], [333, 145], [332, 387], [293, 305], [271, 255], [247, 209], [286, 438], [244, 382], [213, 345], [184, 310]] },
  { right: 1, flat: [[865, 535], [808, 483], [769, 424], [744, 365], [731, 312], [845, 332], [839, 247], [836, 195], [839, 146], [907, 328], [921, 240], [932, 183], [943, 131], [962, 352], [975, 323], [978, 314], [970, 338], [1007, 395], [1023, 379], [1028, 372], [1017, 388]] },
];
const boxes = all.map(({ flat: [[x, y]] }) => ({ x, y, size: 400, turn: 0 })), which = ([x]) => boxes[0].x === x ? 0 : 1;
const steps = {
  search({ data, width }) {
    const [x, y] = all[0].flat[9], row = 4 * width * y;
    return data[row] === data[row + 4 * x] ? [] : boxes;
  },
  study(view, box) {
    const { right, flat } = all[which([box.x])];
    return { sure: 1, right, places: flat.map(([x, y]) => [x, y, 0]) };
  },
  next: ([wrist]) => boxes[which(wrist)],
  mend: () => ({}),
};
const here = { missing: () => [], open: async () => steps };
const away = { what: "Finds hands with MediaPipe", by: "By Google", licence: "Apache 2.0 licence", missing: () => [{ size: 123210416 }] };

export default {
  ...node,
  async execute(context) {
    return find(context, here);
  },
  display: context => card(context, context.ports.image.connected ? here : away),
};
