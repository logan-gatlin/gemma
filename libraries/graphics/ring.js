import { instruments } from "@gemma/core";
import { grip, pin } from "./board.js";

const { abs, atan2, hypot, max, min, PI, round, sqrt } = Math;
export const width = 266, height = 154, middle = [width / 2, height / 2];
const arm = width / 2 - 14;
export const largest = image => max(...image ? [image.texture.width, image.texture.height] : [1920]) / 2;
export const armOf = (radius, image) => arm * sqrt(max(0, min(1, radius / largest(image))));
export const tidy = radius => Number(radius.toFixed(radius < 10 ? 1 : 0));
export const radiusOf = (length, image) => tidy(largest(image) * max(0, min(1, length / arm)) ** 2);
export const slack = "#0b1013a0";

export function polar(old, to) {
  const long = hypot(...old), grown = hypot(...to) - long, turned = atan2(to[1], to[0]) - atan2(old[1], old[0]);
  const angle = turned - 2 * PI * round(turned / (2 * PI)), along = abs(angle) * long;
  return { grown: abs(grown) < 0.3 * along ? 0 : grown, angle: along < 0.3 * abs(grown) ? 0 : angle };
}

export function pull({ start, inputs, dx, shift }) {
  if (!dx) return {};
  return { radius: radiusOf(armOf(start.radius, inputs.image) + dx * 26 * (shift ? 0.1 : 1), inputs.image) };
}

export function ring(ports, radii) {
  const image = ports.image.value, locked = ports.radius.connected, color = locked ? instruments.ivory : instruments.amber;
  if (!radii || !image) return {};
  const [x, y] = middle, [across, up] = radii.map(n => armOf(n, image));
  return {
    paint(p) {
      const oval = `M${x - across} ${y}a${across} ${up} 0 0 1 ${2 * across} 0a${across} ${up} 0 0 1 ${-2 * across} 0Z`;
      const spokes = `M${x + across} ${y}H${x}` + (radii[0] === radii[1] ? "" : `V${y - up}`);
      p.path(oval + spokes, slack, 4);
      p.path(oval + spokes, color, 1.8);
      p.draw.circle(x, y, 3.4, { fill: slack });
      p.draw.circle(x, y, 2.4, { fill: color });
      if (!locked) p.ways([x + across, y], 6.5, color);
      pin(p, [x + across, y], { locked, dot: instruments.amber });
    },
    grips: locked ? [] : [grip([x + across, y], "pull", 13)],
  };
}
