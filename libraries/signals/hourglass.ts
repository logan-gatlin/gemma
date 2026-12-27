import { gp, type Vector2 } from "@gemma/core";
import { canvas } from "@gemma/ui";

export const period = 1.2;
const size = 124, center = size / 2, flip = 0.3, radius = 1.65, pitch = 4.5;
const chamber: readonly Vector2[] = [[-26, -37], [26, -37], [26, -26], [23, -20], [2, -2], [-2, -2], [-23, -20], [-26, -26]];
const rim: readonly Vector2[] = [[-32, -43], [32, -43]], wall: readonly Vector2[] = [[-29, -39], [-29, -25], [-25, -18], [-4, 0]];

const holds = (x: number, y: number) => chamber.every(([a, b], i) => {
  const [u, v] = chamber[(i + 1) % chamber.length];
  return (u - a) * (-y - b) - (v - b) * (x - a) >= radius * Math.hypot(u - a, v - b);
});
const seats = Array.from({ length: 9 }, (_, row) => Array.from({ length: 13 }, (_, i): Vector2 => [(i - 6 + (row % 2) / 2) * pitch, 35.3 - row * 3.9]))
  .flat().filter(([x, y]) => holds(x, y));
const count = Math.round(seats.length * 0.72);
const lowest = (slope: number) => ([x, y]: Vector2, [u, v]: Vector2) => v - y + slope * (Math.abs(x) - Math.abs(u)) || x - u;
const mound = seats.toSorted(lowest(0.42)).slice(0, count);
const hopper = seats.map(([x, y]): Vector2 => [-x, -y]).sort(lowest(0)).slice(0, count);
const landing = [mound[0][1]];
for (const [i, [, y]] of mound.entries()) landing.push(Math.min(landing[i], y - pitch));

export function hourglass(flow: { readonly start: number; readonly end: number } | null) {
  const cycle = flow && { elapsed: Math.max(0, performance.now() / 1000 - flow.start), remaining: flow.end - performance.now() / 1000 };
  const phase = cycle ? (Math.round(cycle.elapsed * 1e6) % (period * 1e6)) / 1e6 : 0;
  const turn = phase < flip ? phase / flip : 0, angle = Math.PI * turn * turn * (3 - 2 * turn);
  const c = Math.cos(angle), s = Math.sin(angle), rotate = ([x, y]: Vector2): Vector2 => [x * c - y * s, x * s + y * c];
  const path = (points: readonly Vector2[], closed?: boolean) => gp.trail(points.map(([x, y]) => [center + x, center + y]), closed);
  const brightness = cycle ? Math.min(1, cycle.elapsed / 0.12, cycle.remaining / 0.16) : 0;
  const glass = gp.blend("#729997", "#88f6db", brightness), sand = gp.blend("#bb9460", "#ffb653", brightness);
  return canvas(size, size, p => {
    p.rect(0, 0, size, size, "glass");
    for (const side of [1, -1]) {
      const project = (points: readonly Vector2[]) => points.map(([x, y]) => rotate([side * x, side * y]));
      p.path(path(project(chamber), true), { fill: "#102326" });
      p.path(path(project(rim)), { stroke: glass, width: 5 });
      for (const way of [1, -1]) p.path(path(project(wall.map(([x, y]): Vector2 => [way * x, y]))), { stroke: glass, width: 2.6 });
    }
    const grain = ([x, y]: Vector2) => p.circle(center + x, center + y, radius, sand);
    if (phase < flip) return seats.map(rotate).sort(lowest(0.42 * Math.max(0, 1 - 3 * turn))).slice(0, count).forEach(grain);
    const progress = (count - 1 + landing[count - 1] / pitch) * (phase - flip) / (period - flip);
    let settled = 0;
    for (let i = 0; i < count; i++) {
      const y = (progress - i) * pitch;
      grain(y < 0 ? hopper[count - 1 - i] : y < landing[settled] ? [0, y] : mound[settled++]);
    }
  });
}
