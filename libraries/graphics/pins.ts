import { gp, type Pull, type Handler, type Vector2 } from "@gemma/core";
import { canvas, moved, type Pen, type Place } from "@gemma/ui";
import { number, typeOf, vectors } from "@gemma/core/internal.ts";
import { chosen as ringed, clip, handle } from "./board.ts";
import type { Points } from "./quad.ts";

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
        type, id: key + "." + i, onPress: ({ value }) => ({ [key]: change(i ? [point[0], value] : [value, point[1]]) }),
      } : { fill: "glass", color: locked ? "cable" : "quiet", unit: "px" });
    }
  }).ports({ input: key });
}

export function handles(p: Pen, key: string, frame: Place, points: Points, home: Points, chosen: number, select: (i: number) => void, ink: string, corners: readonly (Vector2 | null)[] | null) {
  const { minus, plus } = vectors, { hypot } = Math, unit = 1 / frame.scale;
  const replace = (i: number, point: Vector2) => (corners?.length ? corners : points).with(i, point);
  const spots = points.map(frame.at), middle = spots.reduce<Vector2>((sum, at) => plus(sum, at, 0.25), [0, 0]);
  p.rect(...frame.box, { stroke: "bright", width: 1.4 });
  p.rect(0, 0, face.width, face.height, { cursor: "grab", onDrag: ({ dx, dy }) => {
    if (!dx && !dy) return;
    const by = [moved(0, dx, unit), moved(0, -dy, unit)];
    return { [key]: [...points.map(point => plus(point, by)), ...corners?.slice(4) ?? []] };
  } });
  p.rect(4, 4, face.width - 8, face.height - 8, {}, () => {
    for (const line of clip([...spots, spots[0]], face)) {
      p.path(line, { stroke: "#0b1013b0", width: 3.5 });
      p.path(line, { stroke: ink, width: 1.7 });
    }
    spots.forEach((spot, i) => {
      const away = minus(spot, middle), length = hypot(...away);
      const at = gp.within(length && length < 26 ? plus(middle, away, 26 / length) : spot, face, 15);
      if (hypot(...minus(at, spot)) > 1) p.path([spot, at], { stroke: ink, opacity: 0.65 });
      const onDrag: Handler = pull => {
        select(i);
        if (pull.dx || pull.dy) return { [key]: replace(i, pulled(points[i], home[i], unit, pull)) };
      };
      if (i === chosen) ringed(p, at, 10.5, 2, key, ink);
      handle(p, at, { port: key, r: 8, hitRadius: 13, dot: i === chosen ? ink : "bright", onDrag });
    });
  });
}
