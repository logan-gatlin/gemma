import { gp, instruments } from "@gemma/core";
import { hub, pin } from "./board.js";

const { abs, atan2, cos, hypot, max, min, PI, round, sin, sqrt } = Math;
const width = 266, height = 154;
export const middle = [width / 2, height / 2];
const largest = image => max(...image ? [image.texture.width, image.texture.height] : [1920]) / 2;
const armed = (least, most) => ({
  armOf: (radius, image) => least + (most - least) * sqrt(max(0, min(1, radius / largest(image)))),
  radiusOf: (long, image) => largest(image) * max(0, min(1, (long - least) / (most - least))) ** 2,
});
const beam = armed(0, width / 2 - 14);
export const lever = armed(16, height / 2 - 14);

export function polar(old, to) {
  const long = hypot(...old), grown = hypot(...to) - long, turned = atan2(to[1], to[0]) - atan2(old[1], old[0]);
  const angle = turned - 2 * PI * round(turned / (2 * PI)), along = abs(angle) * long;
  return { grown: abs(grown) < 0.3 * along ? 0 : grown, angle: along < 0.3 * abs(grown) ? 0 : angle };
}

export function heads(p, [x, y], out, along, across) {
  for (const angle of [...along ? [out] : [], ...across ? [out + PI / 2, out - PI / 2] : []])
    p.head([x + 9 * cos(angle), y + 9 * sin(angle)], angle, instruments.amber);
}

export function pull({ start: { radius }, inputs: { image }, dx, moved }) {
  const long = beam.armOf(radius, image);
  return { radius: moved(radius, dx, way => beam.radiusOf(long + way, image)) };
}

export function ring(ports, radii) {
  const image = ports.image.value, locked = ports.radius.connected, color = locked ? instruments.mint : instruments.amber;
  if (!radii || !image) return {};
  const [x, y] = middle, [across, up] = radii.map(n => beam.armOf(n, image));
  return {
    paint(p) {
      p.guide(gp.oval(middle, across, up) + `M${x + across} ${y}H${x}` + (radii[0] === radii[1] ? "" : `V${y - up}`), color, 1.8);
      hub(p, middle, color);
      if (!locked) across < 26 ? p.head([x + across + 9, y], 0, color) : p.ways([x + across, y], 6.5, color);
      pin(p, [x + across, y], { locked, dot: instruments.amber });
    },
    grips: [instruments.grip([x + across, y], !locked && "pull")],
  };
}
