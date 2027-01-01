import type { Vector2 } from "../libraries/core/index.ts";

export interface Pulled { readonly press: Vector2; readonly way: Vector2; readonly fine: Vector2 }
export interface Reached extends Pulled { readonly off: number; readonly spill: number }
export type Try = (pulled: Pulled) => Pick<Reached, "off" | "spill">;
export interface Room { readonly spots: readonly Vector2[]; readonly drags: boolean; readonly low: Vector2; readonly high: Vector2 }

const strange = 1e6, near = 1e-9, least = 1 / 512, turns = 12, starts = 3, still: Vector2 = [0, 0];

const whole = (parts: readonly number[]) => Math.sqrt(parts.reduce((sum, part) => sum + part * part, 0));

export function gap(a: unknown, b: unknown): number {
  if (a === b) return 0;
  if (typeof a === "number" && typeof b === "number") {
    return Math.abs(a - b);
  }
  if (Array.isArray(a) && Array.isArray(b)) return a.length < b.length ? paired(a, b) : paired(b, a);
  if (!a || !b || typeof a !== "object" || typeof b !== "object" || Array.isArray(a) || Array.isArray(b)) return strange;
  const [one, other] = [a, b] as Record<string, unknown>[];
  return whole([...new Set([...Object.keys(one), ...Object.keys(other)])].map(key => gap(one[key], other[key])));
}

function paired(few: readonly unknown[], many: readonly unknown[]) {
  const spare = many.length - few.length;
  let costs: number[] = Array(spare + 1).fill(0);
  for (const [at, own] of few.entries()) {
    let best = Infinity;
    costs = costs.map((cost, skipped) => best = Math.min(best, cost + gap(own, many[at + skipped]) ** 2));
  }
  return strange * spare + Math.sqrt(Math.min(...costs));
}

export const cost = ({ off, spill }: Pick<Reached, "off" | "spill">) => Math.hypot(off, spill);
const moved = ([x, y]: Vector2, turn: number, by: number): Vector2 => [x + by * Math.cos(2 * Math.PI * turn / turns), y + by * Math.sin(2 * Math.PI * turn / turns)];

export function hope(attempt: Try, { spots: [press], drags }: Room): number {
  const ways = drags ? [4, 16].flatMap(by => Array.from({ length: 8 }, (_, i) => moved(still, i * turns / 8, by))) : [still];
  return Math.min(...ways.map(way => cost(attempt({ press, way, fine: still }))));
}

export function reach(attempt: Try, { spots, drags, low, high }: Room, was: number, late: () => boolean): Reached | undefined {
  let top: Reached | undefined;
  const tried = (pulled: Pulled): Reached => {
    const made = { ...pulled, ...attempt(pulled) };
    if (!top || cost(made) < cost(top)) top = made;
    return made;
  };
  const inside = ({ press, way, fine }: Pulled) => [0, 1].every(side => {
    const at = press[side] + way[side] + fine[side];
    return at >= low[side] && at <= high[side];
  });
  const presses: (Reached & { readonly hope: number })[] = [];
  for (const press of spots) {
    if (presses.length && late()) break;
    const own = tried({ press, way: still, fine: still });
    let hope = cost(own);
    if (drags) for (const by of [6, 40]) for (let turn = 0; turn < turns; turn += 3) {
      const pulled = { press, way: moved(still, turn, by), fine: still };
      if (inside(pulled)) hope = Math.min(hope, cost(tried(pulled)));
    }
    presses.push({ ...own, hope });
  }
  if (!drags) return presses.sort((a, b) => cost(a) - cost(b))[0];
  presses.sort((a, b) => a.hope - b.hope);
  const calm = (own: Reached) => Math.abs(own.off - was) <= near;
  let best: Reached | undefined;
  for (const start of [true, false].flatMap(still => presses.filter(own => calm(own) === still).slice(0, starts))) {
    const found = descend(start);
    if (!best || cost(found) < cost(best)) best = found;
    if (!cost(best) || late()) break;
  }
  return top && centred(best && cost(best) <= cost(top) ? best : top);

  function descend(start: Reached): Reached {
    let own = start;
    const around = (part: "way" | "fine", from: Reached, by: number) => {
      for (let turn = 0; turn < turns; turn++) {
        const next = { press: own.press, way: own.way, fine: own.fine, [part]: moved(from[part], turn, by) };
        if (!inside(next)) continue;
        const made = tried(next);
        if (cost(made) < cost(own)) own = made;
      }
    };
    for (let by = 3; by < Math.hypot(high[0] - low[0], high[1] - low[1]) && cost(own) && !late(); by *= 1.5) around("way", start, by);
    for (const part of ["way", "fine"] as const) {
      if (part === "fine" && !own.off) break;
      for (let by = part === "way" ? Math.max(4, Math.hypot(...own.way) / 3) : 10; by > least && cost(own) && !late();) {
        const before = own;
        around(part, own, by);
        if (own === before) by /= 2;
      }
    }
    return own;
  }

  function centred(own: Reached): Reached {
    const part = own.fine.some(Boolean) ? "fine" : "way";
    if (!own[part].some(Boolean)) return own;
    for (const side of [0, 1]) {
      const shifted = (by: number): Pulled => ({ press: own.press, way: own.way, fine: own.fine, [part]: own[part].map((at, i) => i === side ? at + by : at) });
      const edge = (toward: number) => {
        let far = 0;
        for (let by = 1 / 64; by <= 1; by *= 2) {
          const next = shifted(toward * by);
          if (!inside(next) || cost(tried(next)) !== cost(own)) break;
          far = toward * by;
        }
        return far;
      };
      own = tried(shifted((edge(-1) + edge(1)) / 2));
    }
    return own;
  }
}
