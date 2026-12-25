import { gp, instruments, plural, vectors } from "@gemma/core";

const { abs, cos, hypot, max, min, PI, round, sin } = Math, { dot } = vectors;

export const home = [32, 24];
export function angles(view) {
  if (!Array.isArray(view) || view.length !== 2 || !view.every(Number.isFinite) || abs(view[1]) > 90) throw "A view has two angles, the second from -90 to 90";
}

export function orbit(view) {
  const [a, b] = view.map(n => n * PI / 180);
  const right = [cos(a), 0, -sin(a)], up = [-sin(a) * sin(b), cos(b), -cos(a) * sin(b)];
  const toward = [sin(a) * cos(b), sin(b), cos(a) * cos(b)];
  return { right, up, toward, look: v => [dot(v, right), dot(v, up), dot(v, toward)] };
}

export const front = orbit([0, 0]);

export function lookAround({ start: { view }, dx, dy, fine = 1, settled }) {
  if (!dx && !dy) return {};
  const pace = 0.6, around = view[0] - dx * pace;
  const next = [settled(around - 360 * round(around / 360), pace), max(-90, min(90, settled(view[1] + dy * pace, pace)))];
  return { view: fine === 1 && next.every((n, i) => abs(n - home[i]) < 4) ? home : next };
}

export const light = [-0.4, 0.75, 0.53];
export const behind = "#1d3435";
export function shade(way) {
  const lit = dot(way, light) / (hypot(...way) || 1);
  return gp.blend("#1a4742", "#5fb9a2", max(0, round(20 * (0.35 + 0.65 * lit)) / 20));
}

export function scaleBar({ path, text, height }, scale, color = instruments.low) {
  const length = gp.roundUp(20 / scale), y = height - 16;
  path(`M12 ${y}v5h${gp.round(length * scale)}v-5`, color, 1.4);
  text(instruments.numberText(length), 12, y - 5, color, 11, "start");
}

export function counts({ text, width, height }, { vertices, faces }) {
  text(`${plural(vertices / 3, "triangle")}, ${plural(faces.length, "face")}`, width - 12, height - 11, instruments.low, 11, "end");
}
