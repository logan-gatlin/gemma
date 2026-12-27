import type { Numbers, Vector2 } from "@gemma/core";
import { anchors, around, found, grown, inside, upright, whole } from "./tracked-find.ts";
import { sample } from "./tracked-look.ts";
import type { Net } from "./onnx-runtime.ts";
import type { Steps } from "./tracked-follow.ts";

const { cos, sin } = Math, count = 21, usual = 0.2;
const grid = anchors(192, [8, 16, 16, 16]), firm = [0, 1, 2, 3, 5, 6, 9, 10, 13, 14, 17, 18];
const between = (a: Numbers, b: Numbers): Vector2 => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];

function scaleOf(points: readonly Numbers[], solid: readonly ArrayLike<number>[], turn: number) {
  const c = cos(turn), s = sin(turn), turned = solid.map(({ 0: x, 1: y }) => [x * c - y * s, x * s + y * c]);
  const middle = (list: readonly Numbers[]) => [0, 1].map(axis => list.reduce((sum, place) => sum + place[axis], 0) / count), [a, b] = [middle(turned), middle(points)];
  let both = 0, own = 0;
  turned.forEach((place, i) => place.forEach((n, axis) => {
    both += (n - a[axis]) * (points[i][axis] - b[axis]);
    own += (n - a[axis]) ** 2;
  }));
  return both / own;
}

export interface Side { readonly right: number }
export const hands = (palm: Net, hand: Net): Steps<Side> => ({
  search(view) {
    const box = whole(view), all = found(palm.run(sample(view, box, 192, { bare: true })), grid, 192, box);
    return all.map(([first, last, wrist, , middle]) => grown(first, last, upright(wrist, middle), 2.6, -0.5));
  },
  study(view, box) {
    const [flat, [sure], [right], real] = hand.run(sample(view, box, 224)), three = (list: typeof flat) => Array.from({ length: count }, (_, i) => list.subarray(3 * i, 3 * i + 3));
    const points = three(flat).map(([x, y]) => inside(box, [x / 224, y / 224])), solid = three(real), scale = scaleOf(points, solid, box.turn ?? 0);
    return { sure, right, places: points.map(([x, y], i) => [x, y, -scale * solid[i][2]]) };
  },
  mend: ({ right }, old) => ({ right: old.right + usual * (right - old.right) }),
  next: points => around(firm.map(i => points[i]), upright(points[0], between(between(points[6], points[14]), points[10])), 2, -0.1),
});
