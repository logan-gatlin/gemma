import type { Numbers, Vector2, Vector3 } from "@gemma/core";
import { anchors, found, inside, upright, whole, type Spot } from "./tracked-find.ts";
import { side, type Cut } from "./tracked-cut.ts";
import { sample } from "./tracked-look.ts";
import type { Net } from "./onnx-runtime.ts";
import type { Steps } from "./tracked-follow.ts";

const { exp, floor, hypot, max, min } = Math, count = 33, helpers = 2, every = 39, cells = 64, near = 3, firm = 0.5, soft = 6;
const grid = anchors(224, [8, 16, 32, 32, 32]), chance = (n: number) => 1 / (1 + exp(-n));

const round = (hip: Numbers, tip: Numbers): Spot => ({ x: hip[0], y: hip[1], size: 2.5 * hypot(tip[0] - hip[0], tip[1] - hip[1]), turn: upright(hip, tip) });

function refined([x, y]: Vector2, heat: ArrayLike<number>, joint: number): Vector2 {
  const column = floor(x * cells), row = floor(y * cells), last = cells - 1;
  if (min(column, row) < 0 || max(column, row) > last) return [x, y];
  let most = 0, sum = 0, across = 0, down = 0;
  for (let j = max(0, row - near); j <= min(last, row + near); j++) for (let i = max(0, column - near); i <= min(last, column + near); i++) {
    const sure = chance(heat[every * (j * cells + i) + joint]);
    most = max(most, sure);
    sum += sure;
    across += i * sure;
    down += j * sure;
  }
  return most < firm ? [x, y] : [across / sum / cells, down / sum / cells];
}

export const bodies = (finder: Net, joints: Net): Steps<{ readonly cut: Cut }> => ({
  search(view) {
    const box = whole(view);
    return found(finder.run(sample(view, box, 224, { bare: true, low: -1 })), grid, 224, box).map(([, , hip, tip]) => round(hip, tip));
  },
  study(view, box) {
    const [flat, [sure], mask, heat] = joints.run(sample(view, box, side));
    return {
      sure, cut: { box, level: Uint8Array.from(mask, n => 255 * min(1, max(0, n / soft + 0.5)) + 0.5) },
      places: Array.from({ length: count + helpers }, (_, i): Vector3 => {
        const at = 5 * i, [x, y] = inside(box, refined([flat[at] / side, flat[at + 1] / side], heat, i));
        return [x, y, -flat[at + 2] / side * box.size];
      }),
    };
  },
  next: places => round(places[count], places[count + 1]),
});
