import { instruments } from "@gemma/core";
import { grip, pin } from "./board.js";

const { abs, atan2, hypot, max, min, PI, round, sqrt } = Math;
const width = 266, height = 154;
export const middle = [width / 2, height / 2], slack = "#0b1013a0";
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

export function pull({ start: { radius }, inputs: { image }, dx, moved }) {
  const long = beam.armOf(radius, image);
  return { radius: moved(radius, dx, way => beam.radiusOf(long + way, image)) };
}

export function ring(ports, radii) {
  const image = ports.image.value, locked = ports.radius.connected, color = locked ? instruments.ivory : instruments.amber;
  if (!radii || !image) return {};
  const [x, y] = middle, [across, up] = radii.map(n => beam.armOf(n, image));
  return {
    paint(p) {
      const oval = `M${x - across} ${y}a${across} ${up} 0 0 1 ${2 * across} 0a${across} ${up} 0 0 1 ${-2 * across} 0Z`;
      const spokes = `M${x + across} ${y}H${x}` + (radii[0] === radii[1] ? "" : `V${y - up}`);
      p.path(oval + spokes, slack, 4);
      p.path(oval + spokes, color, 1.8);
      p.draw.circle(x, y, 3.4, { fill: slack });
      p.draw.circle(x, y, 2.4, { fill: color });
      if (!locked) across < 26 ? p.head([x + across + 9, y], 0, color) : p.ways([x + across, y], 6.5, color);
      pin(p, [x + across, y], { locked, dot: instruments.amber });
    },
    grips: locked ? [] : [grip([x + across, y], "pull", 13)],
  };
}
