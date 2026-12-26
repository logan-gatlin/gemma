import { gp, instruments, type Hand, type Picture, type Port, type Tools, type Vector2 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { hub, pin } from "./board.ts";

const { abs, atan2, cos, hypot, max, PI, round, sin, sqrt } = Math;
const width = 266, height = 154;
export const middle: Vector2 = [width / 2, height / 2];
const largest = (image: Picture | null) => max(...image ? [image.texture.width, image.texture.height] : [1920]) / 2;
const armed = (least: number, most: number) => ({
  armOf: (radius: number, image: Picture | null) => least + (most - least) * sqrt(clamp(radius / largest(image))),
  radiusOf: (long: number, image: Picture | null) => largest(image) * clamp((long - least) / (most - least)) ** 2,
});
const beam = armed(0, width / 2 - 14);
export const lever = armed(16, height / 2 - 14);

export function polar(old: Vector2, to: Vector2) {
  const long = hypot(...old), grown = hypot(...to) - long, turned = atan2(to[1], to[0]) - atan2(old[1], old[0]);
  const angle = turned - 2 * PI * round(turned / (2 * PI)), along = abs(angle) * long;
  return { grown: abs(grown) < 0.3 * along ? 0 : grown, angle: along < 0.3 * abs(grown) ? 0 : angle };
}

export function heads(p: Tools, [x, y]: Vector2, out: number, along: boolean, across: boolean) {
  for (const angle of [...along ? [out] : [], ...across ? [out + PI / 2, out - PI / 2] : []])
    p.head(x + 9 * cos(angle), y + 9 * sin(angle), angle, instruments.amber);
}

type Pulling = Pick<Hand, "dx" | "moved"> & { readonly start: { readonly image: Picture | null; readonly radius: number | Vector2 | null } };
export function pull({ start: { image, radius }, dx, moved }: Pulling) {
  if (typeof radius !== "number") return {};
  const long = beam.armOf(radius, image);
  return { radius: moved(radius, dx, way => beam.radiusOf(long + way, image)) };
}

export function ring(ports: { readonly image: Port<Picture>; readonly radius: Port }, radii: Vector2 | null) {
  const image = ports.image.value, locked = ports.radius.connected, color = locked ? instruments.mint : instruments.amber;
  if (!radii || !image) return {};
  const [x, y] = middle, [across, up] = radii.map(n => beam.armOf(n, image));
  return {
    paint(p: Tools) {
      p.guide(gp.oval(middle, across, up) + `M${x + across} ${y}H${x}` + (radii[0] === radii[1] ? "" : `V${y - up}`), color, 1.8);
      hub(p, middle, color);
      if (!locked) across < 26 ? p.head(x + across + 9, y, 0, color) : p.ways(x + across, y, 6.5, color);
      pin(p, [x + across, y], { locked, dot: instruments.amber });
    },
    grips: [instruments.grip([x + across, y], !locked && "pull")],
  };
}
