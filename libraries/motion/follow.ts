import { any, boolean, typeOf, color, gp, instruments, number, output, ui, union, vector, type Kind, type Numbers, type Port, type Table, type Remembered, type Tools, type Vector2, type Vector3, type Vector4, delta } from "@gemma/core";
import { dense, clamp, memo, kindsOf, oneOf, traceOf, traced } from "@gemma/core/internal.ts";

export const followed = union(number(), boolean(), vector(2), vector(3), vector(4), color()) as Kind<number | boolean | Vector2 | Vector3 | Vector4>;

export interface Step { readonly gap: number; readonly speed: number }
type Move = (last: Step, shift: number) => { readonly gap: number; readonly speed?: number } | null;
type Followed = number | boolean | Numbers;
export interface State { readonly result?: number | readonly (number | null)[] | null; readonly target?: Followed | null; readonly gap?: Numbers; readonly speed?: Numbers; readonly moving?: boolean }

export function followedOf() {
  const given = typeOf("value"), kinds = given ? kindsOf(given).map(kind => kind.type === "boolean" ? number() : kind) : [number()];
  const unlike = [...new Map(kinds.map(kind => [JSON.stringify(kind), kind])).values()];
  const result = kinds.some(({ type }) => type === "any") ? any() : oneOf(unlike) ?? number();
  return { result: output(result as Kind<number | Numbers>, "The value on its way to the one it follows.") };
}

const colored = memo((type: Kind) => kindsOf(type).some(({ name }) => name === "color"));

const still = { gap: 0, speed: 0 };
const thick = ([r, g, b, alpha = 1]: Numbers) => [r * alpha, g * alpha, b * alpha, alpha];
const between = (n: number, to: number) => Math.max(Math.min(0, to), Math.min(Math.max(1, to), n));

function chased(last: Step | null, shift: number, target: number, move: Move) {
  const { gap, speed = 0 } = last && (last.gap || last.speed || shift) && move(last, shift) || still, least = 1e-12 * Math.max(1, Math.abs(target));
  return !Number.isFinite(gap + speed) || Math.abs(gap) < least && Math.abs(speed) < least ? still : { gap, speed };
}

function chasedAll(last: { readonly gap: Numbers; readonly speed: Numbers } | null, before: Numbers, target: Numbers, isColor: boolean, move: Move) {
  const [from, to] = isColor ? [thick(before), thick(target)] : [before, target], known = last && from.length === to.length;
  const gap: number[] = [], speed: number[] = [], value: number[] = [];
  let over = true;
  for (let k = 0; k < to.length; k++) {
    const next = chased(known ? { gap: last.gap[k], speed: last.speed[k] } : null, from[k] - to[k], to[k], move);
    gap.push(next.gap);
    speed.push(next.speed);
    value.push(to[k] + next.gap);
    over &&= !next.gap && !next.speed;
  }
  if (over || !isColor) return { gap, speed, value: over ? target : value };
  const alpha = between(value[3], target[3] ?? 1);
  return { gap, speed, value: target.map((n, k) => k > 2 ? alpha : between(alpha ? value[k] / alpha : n, n)) };
}

const parts = (value: Followed): Numbers => Array.isArray(value) ? value : [Number(value)];

export function follow(given: { readonly value: Followed | null } & Table<unknown>, last: State, move: Move) {
  const { value: aim } = given, { gap: gaps, speed: speeds, result: previous = null, target: prior } = last, held = dense(previous);
  if (aim === null) return { result: null, target: null };
  if (Object.values(given).includes(null)) return null;
  const listed = Array.isArray(aim), type = listed && typeOf("value"), isColor = !!type && colored(type);
  const target = isColor && listed && aim.length === 3 ? [...aim, 1] : parts(aim);
  const known = prior != null && gaps && speeds && Array.isArray(prior) === listed ? { gap: gaps, speed: speeds } : null, before = known ? parts(prior!) : target;
  const { gap, speed, value } = chasedAll(known, before, target, isColor, move), result = listed ? value : value[0];
  const was = held !== null && Array.isArray(held) === listed ? parts(held) : null;
  const same = was !== null && value.length === was.length && value.every((n, k) => n === was[k]);
  const moving = !same || !known || target.some((n, k) => n !== before[k]);
  if (moving || value !== target) delta();
  if (moving !== last.moving) traced(aim, result);
  else if (moving) traced(aim, result, rate);
  else traced();
  return { result: same ? held : result, gap, speed, moving, target: listed ? target : aim };
}

const width = 212, height = 92, edge = 5, now = width - 13, rate = 24;

export function scaleOf(low: number, high: number): Vector2 {
  const span = high - low;
  if (!(span > 1e-9 * Math.max(1, Math.abs(low), Math.abs(high)))) return [low - 1, high + 1];
  const step = gp.roundUp(span / 4);
  return [Math.floor(low / step + 1e-6) * step, Math.ceil(high / step - 1e-6) * step];
}

type Row = readonly [at: number, target: Numbers, value: Numbers];
interface Chase {
  readonly ports: { readonly value: Port<Followed> };
  readonly outputs: { readonly result: Followed | null };
}

export function chase({ ports, outputs }: Chase, last: Remembered) {
  const target = ports.value.value, value = outputs.result;
  const { mint, amber, travel, screen, dim, axisGlow } = instruments;
  const { now: time, span, points } = traceOf(last);
  const end: Row | null = target === null || value === null ? null : [time, parts(target), parts(value)], count = end ? end[2].length : 1;
  const first = Math.max(0, points.findLastIndex(([at]) => at <= time - span)), tick = (now - edge) / span;
  const x = (at: number) => gp.round(Math.max(edge, now - (time - at) * tick));
  const seen = (points.slice(first) as readonly (readonly [number, Followed, Followed])[]).flatMap(([at, a, b]): Row[] => parts(b).length !== count ? [] : [[at, parts(a), parts(b)]]);
  if (end && Array.isArray(value) && colored(ports.value.shape)) return ui.ports(screen(height, ribbon([...seen, end], x), width), { input: "value", output: "result" });
  const levels = [...seen, ...end ? [end] : []].flatMap(([, a, b]) => [...a, ...b]);
  const range = levels.length ? scaleOf(Math.min(...levels), Math.max(...levels)) : [0, 1];
  const [low, high] = range.map((n, i) => travel("scale" + i, n));
  const y = (n: number) => gp.round(Math.max(8, Math.min(height - 8, height - 14 - (n - low) / (high - low) * (height - 28))));

  return ui.ports(screen(height, p => {
    p.graticule(edge, 14, width - edge, height - 14, 8, 4);
    if (!end) return p.line(width / 2 - 7, height / 2, width / 2 + 7, height / 2, dim, 2.4);
    const rows = [...seen, end], us = rows.map(([at]) => x(at));
    const path = (side: 1 | 2, k: number) => rows.map((row, i) => {
      const u = us[i], v = y(row[side][k]);
      return i && u - us[i - 1] > 6 ? `H${u}V${v}` : `${i ? "L" : "M"}${u} ${v}`;
    }).join("");
    const inks = count > 1 ? [...axisGlow, "#d9b3ff"].map(ink => [gp.fade(ink, 0.5), ink]) : [[amber, mint]];
    for (let k = 0; k < count; k++) p.path(path(1, k), inks[k][0], 1.4);
    for (let k = 0; k < count; k++) p.trace(path(2, k), inks[k][1], 2.4);
    for (let k = 0; k < count; k++) {
      p.draw.circle(now, y(end[1][k]), 3, { fill: inks[k][0] });
      p.draw.circle(now, y(end[2][k]), 4.4, { fill: inks[k][1] });
    }
  }, width), { input: "value", output: "result" });
}

function ribbon(rows: readonly Row[], x: (at: number) => number) {
  const { colorHex } = instruments, us = rows.map(([at]) => x(at)), fillOf = (color: Numbers) => gp.fade(colorHex(color) ?? "#000000", clamp(color[3] ?? 1));
  return (p: Tools) => {
    for (const [side, top, tall] of [[1, 12, 16], [2, 32, height - 44]] as const) {
      if (rows.some(row => row[side][3] < 1)) p.draw.checks(edge, top, width - 2 * edge, tall, 6);
      for (let i = 0, from = edge; i < rows.length; i++) {
        const fill = fillOf(rows[i][side]), last = i === rows.length - 1;
        if (!last && fillOf(rows[i + 1][side]) === fill) continue;
        const to = last ? width - edge : us[i + 1];
        p.draw.rect(from, top, to - from, tall, { fill });
        from = to;
      }
    }
  };
}

interface Plot { readonly x: number; readonly y: number; readonly w: number; readonly h: number; readonly value: number; readonly color: string }

export function bent(key: string, paint: (p: Tools, plot: Plot) => void) {
  const height = 40, plot = { x: 10, y: 8, w: 104, h: height - 16 };
  return ui.number(key, { width, height, inset: 118, sign(p, { value, color }) {
    if (value !== null) paint(p, { ...plot, value, color });
  } });
}
export const stretch = (seconds: number) => seconds / (seconds + 0.5);

export function draw(p: Tools, { x, y, w, h, color }: Omit<Plot, "value">, sample: (at: number) => number) {
  p.trace(gp.trail(Array.from({ length: 41 }, (_, i): Vector2 => [x + w * i / 40, y + h * (1 - sample(i / 40))])), color, 2);
}
