import { any, boolean, typeOf, color, gp, number, output, union, vector, type Kind, type Numbers, type Sets, type Table, type Remembered, type Vector2, type Vector3, type Vector4, delta } from "@gemma/core";
import { dense, clamp, memo, kindsOf, oneOf, traceOf, traced } from "@gemma/core/internal.ts";
import { canvas, moved, travel, type Pen } from "@gemma/ui";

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

export function grid(p: Pen, left: number, top: number, right: number, bottom: number) {
  const across = Array.from({ length: 5 }, (_, i) => `M${left} ${top + (bottom - top) * i / 4}H${right}`);
  const up = Array.from({ length: 9 }, (_, i) => `M${left + (right - left) * i / 8} ${bottom}V${top}`);
  p.path(across.join("") + up.join(""), { stroke: "faint", opacity: 0.4 });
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

export function chase(target: Followed | null, last: Remembered) {
  const { now: time, span, points } = traceOf(last), type = typeOf("value");
  const end: Row | null = target === null || last.result == null ? null : [now, parts(target), parts(last.result)];
  const colors = end && type && colored(type) && Array.isArray(target), x = (at: number) => gp.round(Math.max(edge, now - (time - at) * (now - edge) / span));
  const first = Math.max(0, points.findLastIndex(([at]) => at <= time - span));
  const rows: Row[] = points.slice(first).map(([at, a, b]): Row => [x(at), parts(a as Followed), parts(b as Followed)]).filter(row => row[2].length === end?.[2].length);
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

export function bent(name: string, value: number | null, sample: (t: number, amount: number) => number, peak?: (bounce: number) => number) {
  const wired = !!typeOf(name), wide = 102, tall = 24, x = (t: number) => 10 + wide * t;
  return canvas(width, 44, p => {
    p.rect(0, 0, width, 44, wired ? "glass" : "paper");
    p.show(value, 119, 0, 93, 44, { type: name, fill: "#00000000" });
    if (value === null) return;
    const amount = peak ? value : value / (value + 0.5), at = peak ? peak(value) : amount;
    const y = (t: number) => 34 - tall * sample(t, amount);
    if (peak) p.path([[x(0), 22], [x(1), 22]], { stroke: "faint" });
    p.path(Array.from({ length: 51 }, (_, i) => [x(i / 50), y(i / 50)] as const), { stroke: wired ? "cable" : "bright", width: 2 });
    const cursor = peak ? "ns-resize" : "ew-resize";
    const onDrag: Sets = { [name]: ({ dx, dy }) => {
      if (peak) return moved(value, -dy, 2 / tall, { min: 0, max: 1 });
      if (!dx || dx > 0 && amount >= 0.99) return value;
      const part = clamp(amount + dx / wide, 0, Math.max(amount, 0.99));
      return Number((0.5 * part / (1 - part)).toPrecision(4));
    } };
    p.rect(0, 0, 119, 44, { cursor, onDrag });
    p.circle(x(at), y(at), 7, { fill: "handle", color: "hand", cursor, onDrag });
  }).ports({ input: name });
}
