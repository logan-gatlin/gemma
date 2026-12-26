import { any, boolean, clamp, color, gp, instruments, members, memo, number, output, ui, union, vector, type Face, type Field, type Kind, type Numbers, type Port, type Table, type Ticking, type Tools, type Trace, type Vector2 } from "@gemma/core";

export const followed = union(number(), boolean(), vector(2), vector(3), vector(4), color(3), color(4));

export interface Step { readonly gap: number; readonly speed: number }
type Move = (last: Step, shift: number) => { readonly gap: number; readonly speed?: number } | null;
export interface State { readonly gap: Numbers; readonly speed: Numbers; readonly moving: boolean; readonly target: Trace }
interface Following extends Ticking {
  readonly inputs: { readonly value: Trace } & Table<unknown>;
  readonly shapes: { readonly value: Kind };
  readonly previous: { readonly outputs: { readonly result: number | Numbers | null }; readonly state: State | null } | null;
  saveState(state: State | null): void;
}

export function followedOf({ shapes, connected }: { readonly shapes: { readonly value: Kind }; readonly connected: readonly string[] }) {
  const kinds: readonly Kind[] = connected.includes("value") ? members(shapes.value).map(kind => kind === boolean() ? number() : kind) : [number()];
  const unlike = kinds.filter((kind, i) => kinds.findIndex(other => JSON.stringify(other) === JSON.stringify(kind)) === i);
  const result = kinds.includes(any()) ? any() : unlike.length > 1 ? union(...unlike) : unlike[0] ?? number();
  return { result: output(result as Kind<number | Numbers>, "The value on its way to the one it follows.") };
}

const hasColor = memo((shape: Kind) => members(shape).some(({ name }) => name === "color"));
const colored = (shape: Kind) => typeof shape === "object" && hasColor(shape);

const still = { gap: 0, speed: 0 };
const thick = ([r, g, b, alpha = 1]: Numbers) => [r * alpha, g * alpha, b * alpha, alpha];
const between = (n: number, to: number) => Math.max(Math.min(0, to), Math.min(Math.max(1, to), n));

function chased(last: Step | null, shift: number, target: number, move: Move) {
  const { gap, speed = 0 } = last && move(last, shift) || still, least = 1e-12 * Math.max(1, Math.abs(target));
  return !Number.isFinite(gap + speed) || Math.abs(gap) < least && Math.abs(speed) < least ? still : { gap, speed };
}

function chasedAll(last: Pick<State, "gap" | "speed"> | null, before: Numbers, target: Numbers, isColor: boolean, move: Move) {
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

const parts = (value: Trace): Numbers => Array.isArray(value) ? value : [Number(value)];

export function follow({ inputs, previous, shapes, tick, simulationHz, saveState, recordTrace, rest }: Following, move: Move) {
  const { value: aim } = inputs, last = previous?.state, held = previous?.outputs.result ?? null;
  if (aim === null) saveState(null);
  if (Object.values(inputs).includes(null)) {
    rest();
    return null;
  }
  const listed = Array.isArray(aim), target = parts(aim);
  const known = last && Array.isArray(last.target) === listed ? last : null, before = known ? parts(known.target) : target;
  const { gap, speed, value } = chasedAll(known, before, target, listed && colored(shapes.value), move), result = listed ? value : value[0];
  const same = held !== null && Array.isArray(held) === listed && value.length === parts(held).length && value.every((n, k) => n === parts(held)[k]);
  const moving = !same || !known || target.some((n, k) => n !== before[k]);
  saveState({ gap, speed, moving, target: aim });
  if (!moving && value === target) rest();
  if (moving !== last?.moving || moving && tick % Math.max(1, Math.round(simulationHz / rate)) === 0) recordTrace(aim, result);
  return { result: same ? held : result };
}

const width = 212, height = 92, edge = 5, now = width - 13, rate = 24;

export function scaleOf(low: number, high: number): Vector2 {
  const span = high - low;
  if (!(span > 1e-9 * Math.max(1, Math.abs(low), Math.abs(high)))) return [low - 1, high + 1];
  const step = gp.roundUp(span / 4);
  return [Math.floor(low / step + 1e-6) * step, Math.ceil(high / step - 1e-6) * step];
}

type Row = readonly [at: number, target: Numbers, value: Numbers];
interface Chase extends Pick<Face, "trace"> {
  readonly ports: { readonly value: Port<Trace> };
  readonly outputs: { readonly result: Trace };
}

export function chase({ trace, ports, outputs }: Chase) {
  const target = ports.value.value, value = outputs.result;
  const { mint, amber, travel, screen, dim, axisGlow } = instruments;
  const { now: time, span, points } = trace ?? { now: 0, span: 4, points: [] };
  const end: Row | null = target === null || value === null ? null : [time, parts(target), parts(value)], count = end ? end[2].length : 1;
  const first = Math.max(0, points.findLastIndex(([at]) => at <= time - span)), tick = (now - edge) / span;
  const x = (at: number) => gp.round(Math.max(edge, now - (time - at) * tick));
  const seen = points.slice(first).flatMap(([at, a, b]): Row[] => a === null || b === null || parts(b).length !== count ? [] : [[at, parts(a), parts(b)]]);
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

export function bent(key: string, rules: Field, paint: (p: Tools, plot: Plot) => void) {
  const height = 40, plot = { x: 10, y: 8, w: 104, h: height - 16 };
  return ui.number(key, { ...rules, width, height, inset: 118, sign(p, { value, color }) {
    if (value !== null) paint(p, { ...plot, value, color });
  } });
}
export const stretch = (seconds: number) => Math.max(0, seconds) / (Math.max(0, seconds) + 0.5);

export function draw(p: Tools, { x, y, w, h, color }: Omit<Plot, "value">, sample: (at: number) => number) {
  p.trace(gp.trail(Array.from({ length: 41 }, (_, i): Vector2 => [x + w * i / 40, y + h * (1 - sample(i / 40))])), color, 2);
}
