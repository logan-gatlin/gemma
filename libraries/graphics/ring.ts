import { gp, typeOf, type Picture, type Sets, type Vector2 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { canvas, moved, type Pen, type Place } from "@gemma/ui";
import { handle } from "./board.ts";

const { abs, atan2, hypot, max, PI, round, sqrt } = Math;
const width = 266, height = 154;
export const middle: Vector2 = [width / 2, height / 2];

export function lever(image: Picture, least = 16, most = height / 2 - 14) {
  const largest = max(image.width, image.height) / 2, span = most - least;
  return {
    arm: (radius: number) => least + span * sqrt(clamp(radius / largest)),
    radius(long: number) {
      const part = clamp((long - least) / span);
      return moved(0, part * span, part * largest / span, { min: 0, max: largest });
    },
  };
}

export function polar(old: Vector2, to: Vector2) {
  const long = hypot(...old), grown = hypot(...to) - long, turned = atan2(to[1], to[0]) - atan2(old[1], old[0]);
  const angle = turned - 2 * PI * round(turned / (2 * PI)), along = abs(angle) * long;
  return { grown: abs(grown) < 0.3 * along ? 0 : grown, angle: along < 0.3 * abs(grown) ? 0 : angle };
}

export function preview(image: Picture | null | undefined, paint: (p: Pen, frame: Place) => void, tall = height) {
  return canvas(width, tall, p => {
    p.rect(0, 0, width, tall, "glass");
    const frame = p.show(image, 5, 5, width - 10, tall - 10);
    if (image) p.rect(4, 4, width - 8, tall - 8, {}, () => paint(p, frame));
  });
}

export function guide(p: Pen, path: string, locked: boolean, center?: Vector2) {
  const stroke = locked ? "cable" : "hand";
  p.path(path, { stroke: "#090f13ad", width: 3.5 });
  p.path(path, { stroke, width: 1.7 });
  if (center) p.circle(...center, 3, { fill: stroke, stroke: "#101415" });
}

export function grip(p: Pen, at: Vector2, onDrag: Sets, cross = false) {
  handle(p, at, { r: 8, cross, dot: Object.keys(onDrag).every(name => typeOf(name)) ? "cable" : cross ? "bright" : "hand", onDrag });
  p.circle(...at, 13, { onDrag, cursor: "grab" });
}

export function ring(image: Picture | null | undefined, radius: number | Vector2 | null) {
  return preview(image, p => {
    if (radius === null || !image) return;
    const beam = lever(image, 0, width / 2 - 14), [x, y] = middle;
    const [a, b] = typeof radius === "number" ? [radius, radius] : radius, across = beam.arm(a), up = beam.arm(b);
    const oval = across && up ? gp.oval(middle, across, up) : "";
    guide(p, oval + `M${x + across} ${y}H${x}` + (a === b ? "" : `V${y - up}`), !!typeOf("radius"), middle);
    grip(p, [x + across, y], { radius: ({ dx }) => dx && typeof radius === "number" ? beam.radius(across + dx) : undefined });
  }).ports({ input: "image", output: "image" });
}
