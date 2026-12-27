import type { Size, Vector3 } from "@gemma/core";
import { anchors, around, found, grown, inside, whole } from "./tracked-find.ts";
import { sample } from "./tracked-look.ts";
import type { Net } from "./onnx-runtime.ts";
import type { Steps } from "./tracked-follow.ts";

const { atan2, ceil, exp, max, min } = Math, small = 128, large = 256, count = 478, corners = [33, 263];
const grid = anchors(small, [8, 16, 16, 16]);
const level = (right: ArrayLike<number>, left: ArrayLike<number>) => atan2(left[1] - right[1], left[0] - right[0]);

function* squares(view: Size) {
  const { width, height } = view, size = min(width, height), long = max(width, height), steps = ceil(2 * (long / size - 1));
  yield whole(view);
  for (let i = 0; steps && i <= steps; i++) {
    const at = size / 2 + i / steps * (long - size);
    yield width > height ? { x: at, y: size / 2, size } : { x: size / 2, y: at, size };
  }
}

export const faces = (finder: Net, points: Net): Steps => ({
  search(view) {
    return squares(view).toArray().flatMap(box => found(finder.run(sample(view, box, small, { bare: true, low: -1 })), grid, small, box))
      .map(([first, last, right, left]) => grown(first, last, level(right, left), 1.5, 0));
  },
  study(view, box) {
    const [flat, [sure]] = points.run(sample(view, box, large));
    return { sure: 1 / (1 + exp(-sure)), places: Array.from({ length: count }, (_, i): Vector3 => {
      const at = 3 * i, [x, y] = inside(box, [flat[at] / large, flat[at + 1] / large]);
      return [x, y, -flat[at + 2] / large * box.size];
    }) };
  },
  next: places => around(places, level(places[corners[0]], places[corners[1]]), 1.5, 0),
});
