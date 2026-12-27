import { number, typeOf, type Pull, type Vector2 } from "@gemma/core";
import { canvas, moved } from "@gemma/ui";

export const face = { width: 266, height: 182 };
export const pulled = ([x, y]: Vector2, home: Vector2, unit: number, { dx, dy }: Pull): Vector2 =>
  [moved(x, dx, unit, { stops: [home[0]] }), moved(y, -dy, unit, { stops: [home[1]] })];

export function coordinates(key: string, point: Vector2 | null | undefined, change: (to: Vector2) => unknown) {
  const locked = !!typeOf(key), type = number({ unit: "px", step: 1 });
  return canvas(face.width, 30, p => {
    for (const i of [0, 1]) {
      const x = 136 * i;
      p.show("XY"[i], x, 0, 18, 30, { color: i ? "y" : "x", size: 13 });
      p.show(point?.[i] ?? null, x + 20, 0, 110, 30, point && !locked ? {
        type, id: key + "." + i, onPress: { [key]: ({ value }) => change(i ? [point[0], value] : [value, point[1]]) },
      } : { fill: "glass", color: locked ? "cable" : "quiet", unit: "px" });
    }
  }).ports({ input: key });
}
