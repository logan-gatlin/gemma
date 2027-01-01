import { expect, test } from "bun:test";
import { transforms, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { trackball } from "../libraries/scene/trackball.ts";
import { stand, viewOf } from "../libraries/scene/view.ts";

test("Dragging right takes the front to the right and back through either pole", () => {
  const { right, up, forward } = viewOf(stand), { dot, times } = vectors;
  for (const tilt of [90, -90, 89.999999, -90.000001]) {
    const rotation: Vector3 = [42, tilt, 217], start = transforms.from({ rotation });
    const drag = trackball(rotation, 70), turned = transforms.from({ rotation: drag({ dx: 35 * Math.PI, dy: 0 }) });
    const back = transforms.from({ rotation: drag({ dx: 0, dy: 0 }) });
    for (const key of ["x", "y", "z"] as const) {
      expect(dot(turned[key], right)).toBeCloseTo(dot(start[key], times(forward, -1)), 10);
      expect(dot(turned[key], up)).toBeCloseTo(dot(start[key], up), 10);
      expect(dot(turned[key], forward)).toBeCloseTo(dot(start[key], right), 10);
      back[key].forEach((n, i) => expect(n).toBeCloseTo(start[key][i], 10));
    }
  }
});
