import { still } from "./still.js";

export type Bounds = Pick<DOMRect, "width" | "height" | "top" | "bottom">;
interface Host { getBoundingClientRect(): Bounds }
export interface Motion {
  goal(box: Bounds): number;
  draw(value: number, now: number, scale: number): void;
  rest?(): boolean | void;
  alive?(now: number): boolean;
}
interface Running extends Motion {
  host: Host; at: number; stale: boolean; scale: number; slow: number; rests?: boolean; moved?: boolean;
}
const all = new Set<Running>();
export const part = (at: number, from: number, to: number) => Math.max(0, Math.min(1, (at - from) / (to - from)));
export const soft = (at: number) => at * at * (3 - 2 * at);

let frame = 0, last = 0;
function run(now: number) {
  const spent = Math.max(0, Math.min(100, now - last)), near = 1 - Math.exp(-spent / 95);
  let more = false;
  last = now;
  for (const one of all) {
    const box = one.host.getBoundingClientRect();
    if (box.bottom < -40 || box.top > innerHeight + 40 || !box.width) { one.at = NaN; one.stale = true; continue; }
    const goal = one.goal(box), next = still || Number.isNaN(one.at) || Math.abs(goal - one.at) < 0.0002 ? goal : one.at + (goal - one.at) * near, moves = next !== one.at || one.stale || !!one.alive?.(now);
    one.at = next;
    if (moves) {
      one.slow = Math.max(0, one.slow + (one.moved && spent > 26 ? 1 : -1));
      if (one.slow > 20 && one.scale > 0.5) { one.scale = Math.max(0.5, one.scale - 0.15); one.slow = 0; }
      one.stale = false;
      one.draw(next, now, one.scale);
      one.rests = more = true;
    } else if (one.rests) { one.rests = !!one.rest?.(); more ||= one.rests; }
    one.moved = moves;
  }
  frame = more ? requestAnimationFrame(run) : 0;
}
export const wake = () => { if (!frame) { last = performance.now() - 16; frame = requestAnimationFrame(run); } };
export function act(host: Host, { goal, draw, rest, alive }: Motion) {
  const one = { host, goal, draw, rest, alive, at: NaN, stale: true, scale: 1, slow: 0 };
  all.add(one); draw(goal(host.getBoundingClientRect()), performance.now(), 1); wake();
  return (fresh?: boolean) => { if (fresh === true) one.at = NaN; one.stale = true; wake(); };
}
export const read = (steps: HTMLElement[], line: () => number) => () => {
  const y = innerHeight * line(), tops = steps.map(step => step.getBoundingClientRect().top), at = tops.findLastIndex(top => top <= y);
  if (at < 0) return Math.max(-1, (y - tops[0]) / innerHeight);
  return at + 1 < tops.length ? at + (y - tops[at]) / (tops[at + 1] - tops[at]) : at + Math.min(1, (y - tops[at]) / steps[at].offsetHeight);
};
addEventListener("scroll", wake, { passive: true });
addEventListener("resize", () => { for (const one of all) one.stale = true; wake(); });
