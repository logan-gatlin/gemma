import { gp, delta, type Kind, type Numbers, type Handler, type Vector2 } from "@gemma/core";
import { controlling, clamp, grid, memo, kindsOf, plugged, shades, typeOf } from "@gemma/core/internal.ts";
import { canvas, moved, travel } from "@gemma/ui";

export type Target = number | boolean | Numbers;
export type Followed<T> = T extends boolean ? number : T;

export interface Step { readonly gap: number; readonly speed: number }
type Move = (last: Step, shift: number) => { readonly gap: number; readonly speed?: number } | null;
interface Motion { readonly result?: number | Numbers; readonly target?: Target; readonly gap?: Numbers; readonly speed?: Numbers; readonly moving?: boolean }

const partsOf = (type?: Kind): readonly Kind[] => kindsOf(type).flatMap(kind => kind.type === "array" ? partsOf(kind.items) : [kind]);

const alternatives = memo((type: Kind) => partsOf(type));
function colorOf(value: Target | undefined) {
  if (!Array.isArray(value)) return null;
  const type = typeOf<Kind>("value");
  if (!type) return null;
  const kinds = alternatives(type);
  if (kinds.some(k => k.name !== "color" && (k.type === "any" || k.type === "vector" && k.length === value.length))) return null;
  return kinds.some(k => k.name === "color") ? shades.from(value) : null;
}

const still = { gap: 0, speed: 0 };
const thick = ([r, g, b, alpha]: Numbers) => [r * alpha, g * alpha, b * alpha, alpha];
const between = (n: number, to: number) => Math.max(Math.min(0, to), Math.min(Math.max(1, to), n));

function chased(last: Step, shift: number, target: number, move: Move) {
  const { gap, speed = 0 } = (last.gap || last.speed || shift) && move(last, shift) || still, least = 1e-12 * Math.max(1, Math.abs(target));
  return !Number.isFinite(gap + speed) || Math.abs(gap) < least && Math.abs(speed) < least ? still : { gap, speed };
}

function chasedAll(last: { readonly gap: Numbers; readonly speed: Numbers } | null, before: Numbers, target: Numbers, isColor: boolean, move: Move) {
  const [from, to] = isColor ? [thick(before), thick(target)] : [before, target];
  const gap: number[] = [], speed: number[] = [], value: number[] = [];
  let over = true;
  for (let k = 0; k < to.length; k++) {
    const next = last && k < from.length ? chased({ gap: last.gap[k], speed: last.speed[k] }, from[k] - to[k], to[k], move) : still;
    gap.push(next.gap);
    speed.push(next.speed);
    value.push(to[k] + next.gap);
    over &&= !next.gap && !next.speed;
  }
  if (over || !isColor) return { gap, speed, value: over ? target : value };
  const alpha = between(value[3], target[3]);
  return { gap, speed, value: target.map((n, k) => k > 2 ? alpha : between(alpha ? value[k] / alpha : n, n)) };
}

const parts = (value: Target): Numbers => Array.isArray(value) ? value : [Number(value)];

function follow(aim: Target, last: Motion, move: Move) {
  const { gap: gaps, speed: speeds, result: held, target: prior } = last;
  const listed = Array.isArray(aim), color = colorOf(aim);
  const target = color ?? parts(aim);
  const known = prior != null && gaps && speeds && Array.isArray(prior) === listed ? { gap: gaps, speed: speeds } : null, before = known ? parts(prior!) : target;
  const { gap, speed, value } = chasedAll(known, before, target, !!color, move), result = listed ? value : value[0];
  const was = held !== undefined && Array.isArray(held) === listed ? parts(held) : null;
  const same = was !== null && value.length === was.length && value.every((n, k) => n === was[k]);
  const moving = !same || !known || target.some((n, k) => n !== before[k]);
  if (moving || value !== target) delta();
  return { result: same && held !== undefined ? held : result, gap, speed, moving, target: listed ? target : aim };
}

const width = 212, height = 92, edge = 5, now = width - 13, rate = 24;

export function scaleOf(low: number, high: number): Vector2 {
  const span = high - low;
  if (!(span > 1e-9 * Math.max(1, Math.abs(low), Math.abs(high)))) return [low - 1, high + 1];
  const step = gp.roundUp(span / 4);
  return [Math.floor(low / step + 1e-6) * step, Math.ceil(high / step - 1e-6) * step];
}

type Row = readonly [x: number, target: Numbers, value: Numbers];

function ribbon(rows: readonly Row[]) {
  return gp.canvas(({ draw }) => {
    for (const [side, top, tall] of [[1, 12, 16], [2, 32, height - 44]] as const) {
      if (rows.some(row => row[side][3] < 1)) draw.checks(edge, top, width - 2 * edge, tall, 6);
      for (let i = 0, from = edge; i < rows.length; i++) {
        const fill = gp.hex(rows[i][side]), next = rows[i + 1];
        if (next && gp.hex(next[side]) === fill) continue;
        const to = next ? next[0] : width - edge;
        draw.rect(from, top, to - from, tall, { fill });
        from = to;
      }
    }
  }, { width, height }).absolute().inset(0);
}

const span = 4;
type Sample = readonly [number, Target, Target];

export class Follower {
  private motion: Motion = {};
  private time = 0;
  private points: Sample[] = [];
  private list = false;

  advance<T extends Target>(value: T, move: Move): { result: Followed<T> };
  advance(value: Target, move: Move) {
    const { points, time, motion: previous } = this, next = follow(value, previous, move);
    this.motion = next;
    this.list = Array.isArray(value) && kindsOf(typeOf<Kind>("value")).some(kind => kind.type === "array");
    if (this.list) points.length = 0;
    else if (next.moving || previous.moving || points.length && time - points.at(-1)![0] < span) {
      this.time = performance.now() / 1000;
      if (next.moving !== previous.moving || next.moving && Math.floor(this.time * rate + 1e-9) !== Math.floor(time * rate + 1e-9)) {
        while (points.length >= 512 || points.length > 1 && points[1][0] <= this.time - span) points.shift();
        points.push([this.time, next.target, next.result]);
      }
    }
    return { result: next.result };
  }

  display(target: Target | undefined) {
    if (this.list && Array.isArray(target) && Array.isArray(this.motion.result)) return bars(target, this.motion.result);
    return chase(target, this.motion, this.time, this.points);
  }
}

function bars(target: Numbers, result: Numbers) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!target.length) return p.show("[ ]", 0, 0, width, height, { color: "quiet" });
    const count = Math.min(target.length, 100), step = (width - 2 * edge) / count;
    const at = (i: number) => Math.floor(i * target.length / count);
    let low = 0, high = 0;
    for (let i = 0; i < count; i++) {
      const k = at(i);
      low = Math.min(low, target[k], result[k]);
      high = Math.max(high, target[k], result[k]);
    }
    const y = (n: number) => height - 10 - (height - 20) * (n - low) / (high - low || 1), zero = y(0);
    p.path([[edge, zero], [width - edge, zero]], { stroke: "faint" });
    for (let i = 0; i < count; i++) {
      const x = edge + i * step, k = at(i), top = y(result[k]), aim = y(target[k]);
      p.rect(x + step * 0.12, Math.min(top, zero), step * 0.76, Math.max(1, Math.abs(top - zero)), "cable");
      p.path([[x, aim], [x + step, aim]], { stroke: "hand", width: 2 });
    }
  }).ports({ input: "value", output: "result" });
}

function chase(target: Target | undefined, last: Motion, time: number, points: Sample[]) {
  const colors = last.result != null ? colorOf(target) : null;
  const end: Row | null = target === undefined || last.result == null ? null : [now, colors ?? parts(target), parts(last.result)];
  const x = (at: number) => gp.round(Math.max(edge, now - (time - at) * (now - edge) / span));
  const first = Math.max(0, points.findLastIndex(([at]) => at <= time - span));
  const rows: Row[] = points.slice(first).map(([at, a, b]): Row => [x(at), parts(a), parts(b)]).filter(row => row[2].length === end?.[2].length);
  if (end) rows.push(end);
  const panel = canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (colors) return;
    grid(p, edge, 14, width - edge, height - 14);
    if (!end) return void p.show(null, 0, 0, width, height);
    const levels = rows.flatMap(([, a, b]) => [...a, ...b]);
    const [low, high] = scaleOf(Math.min(...levels), Math.max(...levels)).map((n, i) => travel("scale" + i, n));
    const y = (n: number) => gp.round(clamp(height - 14 - (high > low ? (n - low) / (high - low) : 0.5) * (height - 28), 8, height - 8));
    for (const side of [1, 2] as const) end[side].forEach((n, k) => {
      const out = side === 2, many = end[2].length > 1, stroke = many ? ["x", "y", "z", "#d9b3ff"][k] : out ? "cable" : "hand";
      const path = rows.map(([x, a, b], i) => {
        const v = y((out ? b : a)[k]);
        return i && x - rows[i - 1][0] > 6 ? `H${x}V${v}` : `${i ? "L" : "M"}${x} ${v}`;
      }).join("");
      p.path(path, { stroke, width: out ? 2.4 : 1.4, glow: out ? 3 : 0, opacity: many && !out ? 0.5 : 1 });
      p.path(gp.oval([now, y(n)], out ? 4.4 : 3), { fill: stroke });
    });
  }).ports({ input: "value", output: "result" });
  return colors ? panel.relative().child(ribbon(rows)) : panel;
}

export function bent(name: string, value: number | undefined, sample: (t: number, amount: number) => number, peak?: (bounce: number) => number) {
  const wired = plugged(name), wide = 102, tall = 24, x = (t: number) => 10 + wide * t;
  return canvas(width, 44, p => {
    p.rect(0, 0, width, 44, wired ? "glass" : "paper");
    p.show(value, 119, 0, 93, 44, { type: name, fill: "#00000000" });
    if (value === undefined) return;
    const amount = peak ? value : value / (value + 0.5), at = peak ? peak(value) : amount;
    const y = (t: number) => 34 - tall * sample(t, amount);
    if (peak) p.path([[x(0), 22], [x(1), 22]], { stroke: "faint" });
    p.path(Array.from({ length: 51 }, (_, i) => [x(i / 50), y(i / 50)] as const), { stroke: wired ? "cable" : "bright", width: 2 });
    const cursor = peak ? "ns-resize" : "ew-resize";
    const onDrag: Handler = controlling(name, ({ dx, dy }) => {
      if (peak) return { [name]: moved(value, -dy, 2 / tall, { min: 0, max: 1 }) };
      if (!dx || dx > 0 && amount >= 0.99) return { [name]: value };
      const part = clamp(amount + dx / wide, 0, Math.max(amount, 0.99));
      return { [name]: Number((0.5 * part / (1 - part)).toPrecision(4)) };
    });
    p.rect(0, 0, 119, 44, { cursor, onDrag });
    p.circle(x(at), y(at), 7, { fill: "handle", color: "hand", cursor, onDrag });
  }).ports({ input: name });
}
