import { instruments } from "@gemma/core";

const { abs, ceil, floor, hypot, max, min, round } = Math;

export function pull({ length, ring, at }, from, now, [dx, dy], scale) {
  const [x, y] = at(from * length).position, target = [x + dx / scale, y - dy / scale];
  const gap = distance => {
    const [px, py] = at(distance).position;
    return hypot(px - target[0], py - target[1]);
  };
  const steps = max(32, min(800, ceil(length * scale / 2)));
  const gaps = Array.from({ length: steps + 1 }, (_, i) => gap(length * i / steps));
  let best = 0, least = Infinity;
  gaps.forEach((value, i) => {
    if (value > gaps[i - 1] || value > gaps[i + 1]) return;
    const way = abs(i / steps - now), away = ring ? min(way % 1, 1 - way % 1) : way;
    if (value + 0.04 * length * away < least) best = i, least = value + 0.04 * length * away;
  });
  let low = length * max(0, best - 1) / steps, high = length * min(steps, best + 1) / steps;
  for (let i = 0; i < 40; i++) {
    const a = low + (high - low) / 3, b = high - (high - low) / 3;
    if (gap(a) < gap(b)) high = b;
    else low = a;
  }
  const [found] = [(low + high) / 2, low, high].sort((a, b) => gap(a) - gap(b)), share = found / length;
  return ring ? share + round(now - share) : share;
}

export function rest(value, pixels, fine) {
  if (!fine && abs(value - round(value)) * pixels < 4) return round(value) + 0;
  return neat(value, fine ? 1e4 : 1e3);
}
export const neat = (value, parts = 1e4) => round(value * parts) / parts + 0;

export function stand({ length, at }, fraction, side, view) {
  const { position, tangent: [x, y] } = at(fraction * length + side * 1e-6 * length);
  return { place: view.at(position), along: [x, -y] };
}
export const inside = ([x, y], { width, height }, rim = 8) => x > -rim && x < width + rim && y > -rim && y < height + rim;

const finish = locked => locked ? { edge: "#6f7c80", body: "#a9b5b8", light: "#eef2f1", ink: "#59666b" }
  : { edge: "#0f1416", body: "#2a3337", light: "#66737a", ink: instruments.ivory };
const spot = ([x, y], [ux, uy]) => (along, aside, down = 0) => `${x + along * ux - aside * uy} ${y + along * uy + aside * ux + down}`;

export function carriage({ path }, place, way, locked, length = 28, width = 13) {
  const { edge, body, light, ink } = finish(locked), half = (length - width) / 2, at = spot(place, way);
  const lay = (color, wide, down) => path(`M${at(-half, 0, down)}L${at(half, 0, down)}`, color, wide);
  lay("#0b101338", width, 1.8);
  lay(edge, width);
  lay(body, width - 1.8);
  lay(light, width * 0.32, -width * 0.22);
  return ink;
}
export function clamp({ path }, place, way, locked) {
  const { edge, body, light } = finish(locked), at = spot(place, way);
  const lay = (color, wide, down) => path(`M${at(4, -11, down)}L${at(-3, -11, down)}L${at(-3, 11, down)}L${at(4, 11, down)}`, color, wide);
  lay("#0b101338", 6, 1.8);
  lay(edge, 6);
  lay(body, 4.2);
  lay(light, 1.3, -0.8);
}
export function chevron({ path }, place, way, along, color) {
  const at = spot(place, way);
  path(`M${at(along - 1.5, 3)}L${at(along + 1.5, 0)}L${at(along - 1.5, -3)}`, color, 1.7);
}

export const practice = { contours: [Object.freeze({ closed: false, knots: [
  [-450, -160, 0, 0, 280, 0], [0, 0, -160, -270, 160, 270], [450, 160, -280, 0, 0, 0],
] })] };
