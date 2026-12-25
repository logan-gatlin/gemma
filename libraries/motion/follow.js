import { any, boolean, clamp, color, gp, instruments, members, number, output, ui, union, vector } from "@gemma/core";

export const followed = union(number(), boolean(), vector(2), vector(3), vector(4), color(3), color(4));

export function followedOf({ shapes, connected }) {
  const kinds = connected.includes("value") ? members(shapes.value).map(kind => kind === boolean() ? number() : kind) : [number()];
  const unlike = kinds.filter((kind, i) => kinds.findIndex(other => JSON.stringify(other) === JSON.stringify(kind)) === i);
  return { result: output(kinds.includes(any()) ? any() : unlike.length > 1 ? union(...unlike) : unlike[0] ?? number(), "The value on its way to the one it follows.") };
}

const colors = new WeakMap();
function colored(shape) {
  if (!shape || typeof shape !== "object") return false;
  if (!colors.has(shape)) colors.set(shape, members(shape).some(({ name }) => name === "color"));
  return colors.get(shape);
}

const still = { gap: 0, speed: 0 };
const thick = ([r, g, b, alpha = 1]) => [r * alpha, g * alpha, b * alpha, alpha];
const between = (n, to) => Math.max(Math.min(0, to), Math.min(Math.max(1, to), n));

function chased(last, shift, target, move) {
  const { gap, speed = 0 } = last && move(last, shift) || still, least = 1e-12 * Math.max(1, Math.abs(target));
  return !Number.isFinite(gap + speed) || Math.abs(gap) < least && Math.abs(speed) < least ? still : { gap, speed };
}

function chasedAll(last, before, target, isColor, move) {
  const [from, to] = isColor ? [thick(before), thick(target)] : [before, target], known = last && from.length === to.length;
  const gap = [], speed = [], value = [];
  let over = true;
  for (let k = 0; k < to.length; k++) {
    const next = chased(known && { gap: last.gap[k], speed: last.speed[k] }, from[k] - to[k], to[k], move);
    gap.push(next.gap);
    speed.push(next.speed);
    value.push(to[k] + next.gap);
    over &&= !next.gap && !next.speed;
  }
  if (over || !isColor) return { gap, speed, value: over ? target : value };
  const alpha = between(value[3], target[3] ?? 1);
  return { gap, speed, value: target.map((n, k) => k > 2 ? alpha : between(alpha ? value[k] / alpha : n, n)) };
}

export function follow({ inputs, previous, shapes, tick, simulationHz, saveState, recordTrace, rest }, move) {
  const { value: target } = inputs, last = previous?.state, before = last?.target;
  if (target === null) saveState(null);
  if (Object.values(inputs).includes(null)) {
    rest();
    return null;
  }
  const listed = Array.isArray(target);
  const known = last && Array.isArray(before) === listed ? last : null;
  const next = listed ? chasedAll(known, known ? before : target, target, colored(shapes.value), move) : chased(known, before - target, target, move);
  const { gap, speed, value = target + gap } = next, over = listed ? value === target : !gap && !speed, held = previous?.outputs.result;
  const same = listed ? known && value.length === held?.length && value.every((n, k) => n === held[k]) : value === held;
  const moving = !same || !known || (listed ? target.some((n, k) => n !== before[k]) : target !== before);
  saveState({ gap, speed, moving, target });
  if (!moving && over) rest();
  if (moving !== last?.moving || moving && tick % Math.max(1, Math.round(simulationHz / rate)) === 0) recordTrace(target, value);
  return { result: same ? held : value };
}

const width = 212, height = 92, edge = 5, now = width - 13, rate = 24;

export function scaleOf(low, high) {
  const span = high - low;
  if (!(span > 1e-9 * Math.max(1, Math.abs(low), Math.abs(high)))) return [low - 1, high + 1];
  const step = gp.roundUp(span / 4);
  return [Math.floor(low / step + 1e-6) * step, Math.ceil(high / step - 1e-6) * step];
}

const parts = value => Array.isArray(value) ? value : [Number(value)];

export function chase({ trace, ports, output }) {
  const target = ports.value.value, value = output("result");
  const live = target !== null && value !== null, end = live ? [target, value] : null, count = live ? parts(value).length : 1;
  const { mint, amber, travel, screen, dim, axisGlow } = instruments;
  const { now: time, span, points } = trace ?? { now: 0, span: 4, points: [] };
  const first = Math.max(0, points.findLastIndex(([at]) => at <= time - span)), tick = (now - edge) / span;
  const x = at => gp.round(Math.max(edge, now - (time - at) * tick));
  const seen = points.slice(first).filter(([, a, b]) => a !== null && b !== null && parts(b).length === count);
  if (live && Array.isArray(value) && colored(ports.value.shape)) return ui.ports(screen(height, ribbon([...seen, [time, ...end]], x), width), { input: "value", output: "result" });
  const levels = [...seen.flatMap(([, a, b]) => [...parts(a), ...parts(b)]), ...(end ?? []).flatMap(parts)];
  const range = levels.length ? scaleOf(Math.min(...levels), Math.max(...levels)) : [0, 1];
  const [low, high] = range.map((n, i) => travel("scale" + i, n));
  const y = n => gp.round(Math.max(8, Math.min(height - 8, height - 14 - (n - low) / (high - low) * (height - 28))));

  return ui.ports(screen(height, p => {
    p.graticule(edge, 14, width - edge, height - 14, 8, 4);
    if (!live) return p.line(width / 2 - 7, height / 2, width / 2 + 7, height / 2, dim, 2.4);
    const rows = [...seen, [time, ...end]], us = rows.map(([at]) => x(at));
    const path = (side, k) => rows.map((row, i) => {
      const u = us[i], v = y(parts(row[side])[k]);
      return i && u - us[i - 1] > 6 ? `H${u}V${v}` : `${i ? "L" : "M"}${u} ${v}`;
    }).join("");
    const inks = count > 1 ? [...axisGlow, "#d9b3ff"].map(ink => [gp.fade(ink, 0.5), ink]) : [[amber, mint]];
    for (let k = 0; k < count; k++) p.path(path(1, k), inks[k][0], 1.4);
    for (let k = 0; k < count; k++) p.trace(path(2, k), inks[k][1], 2.4);
    for (let k = 0; k < count; k++) {
      p.draw.circle(now, y(parts(target)[k]), 3, { fill: inks[k][0] });
      p.draw.circle(now, y(parts(value)[k]), 4.4, { fill: inks[k][1] });
    }
  }, width), { input: "value", output: "result" });
}

function ribbon(rows, x) {
  const { colorHex } = instruments, us = rows.map(([at]) => x(at)), fillOf = color => gp.fade(colorHex(color), clamp(color[3] ?? 1));
  return p => {
    for (const [side, top, tall] of [[1, 12, 16], [2, 32, height - 44]]) {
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

export function bent(key, rules, paint) {
  const height = 40, plot = { x: 10, y: 8, w: 104, h: height - 16 };
  return ui.number(key, { ...rules, width, height, inset: 118, sign(p, { value, color }) {
    if (value !== null) paint(p, { ...plot, value, color });
  } });
}
export const stretch = seconds => Math.max(0, seconds) / (Math.max(0, seconds) + 0.5);

export function draw(p, { x, y, w, h, color }, sample) {
  p.trace(gp.trail(Array.from({ length: 41 }, (_, i) => [x + w * i / 40, y + h * (1 - sample(i / 40))])), color, 2);
}
