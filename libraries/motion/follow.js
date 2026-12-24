import { boolean, gp, instruments, number, ui, union } from "@gemma/core";

export const followed = union(number(), boolean());

export function follow({ inputs, previous, tick, simulationHz, saveState, recordTrace, rest }, move) {
  if (Object.values(inputs).includes(null)) {
    saveState(null);
    rest();
    return null;
  }
  const target = Number(inputs.value), last = previous?.state;
  let state = last ? move(last, Number(previous.inputs.value) - target) : null;
  const least = 1e-12 * Math.max(1, Math.abs(target)), parts = Object.values(state ?? {});
  if (!parts.every(Number.isFinite) || parts.every(n => Math.abs(n) < least)) state = { gap: 0, speed: 0 };
  const value = target + state.gap;
  const moving = !last || previous.inputs.value !== inputs.value || previous.outputs.value !== value;
  saveState({ ...state, moving });
  if (!moving && !state.gap && !state.speed) rest();
  if (moving !== last?.moving || moving && tick % Math.max(1, Math.round(simulationHz / rate)) === 0) recordTrace(target, value);
  return { value };
}

const width = 212, height = 92, edge = 5, now = width - 13, rate = 24;
const round = n => Math.round(n * 100) / 100;

export function scaleOf(low, high) {
  const span = high - low;
  if (!(span > 1e-9 * Math.max(1, Math.abs(low), Math.abs(high)))) return [low - 1, high + 1];
  const base = 10 ** Math.floor(Math.log10(span / 2)), step = base * [1, 2, 5, 10].find(n => span / (n * base) <= 4);
  return [Math.floor(low / step + 1e-6) * step, Math.ceil(high / step - 1e-6) * step];
}

export function chase({ trace, ports, output }) {
  const target = ports.value.value, value = output("value");
  const live = target !== null && value !== null, end = live ? [Number(target), value] : null;
  const { mint, amber, travel, screen, dim } = instruments;
  const { now: time, span, points } = trace ?? { now: 0, span: 4, points: [] };
  const first = Math.max(0, points.findLastIndex(([at]) => at <= time - span)), tick = (now - edge) / span;
  const x = at => round(Math.max(edge, now - (time - at) * tick));
  const seen = points.slice(first).filter(([, a, b]) => a !== null && b !== null);
  const levels = [...seen.flatMap(([, a, b]) => [a, b]), ...(end ?? [])];
  const range = levels.length ? scaleOf(Math.min(...levels), Math.max(...levels)) : [0, 1];
  const [low, high] = range.map((n, i) => travel("scale" + i, n));
  const y = n => round(Math.max(8, Math.min(height - 8, height - 14 - (n - low) / (high - low) * (height - 28))));

  return ui.ports(screen(height, p => {
    p.graticule(edge, 14, width - edge, height - 14, 8, 4);
    if (!live) return p.line(width / 2 - 7, height / 2, width / 2 + 7, height / 2, dim, 2.4);
    const rows = [...seen, [time, ...end]].map(([at, a, b]) => [x(at), y(a), y(b)]);
    const path = side => rows.map(([u, ...levels], i) => {
      const held = i && u - rows[i - 1][0] > 6;
      return held ? `H${u}V${levels[side]}` : `${i ? "L" : "M"}${u} ${levels[side]}`;
    }).join("");
    p.path(path(0), amber, 1.4);
    p.trace(path(1), mint, 2.4);
    p.draw.circle(now, y(end[0]), 3, { fill: amber });
    p.draw.circle(now, y(value), 4.4, { fill: mint });
  }, width), { input: "value", output: "value" });
}

export function bent(context, key, options, paint) {
  const rowHeight = 40, plot = { x: 10, y: 8, w: 104, h: rowHeight - 16 };
  return ui.ports(instruments.numberFace(context, key, { width, height: rowHeight, inlineEntry: true, ...options },
    (p, { value, color, entry }) => {
      p.well(0, 0, width, rowHeight);
      if (value !== null) paint(p, { ...plot, value, color });
      p.number(value, { x: 118, width: width - 128, size: 16, slots: 1, compact: true, format: options.format, color, entry });
    }), { input: key });
}
export const stretch = seconds => Math.max(0, seconds) / (Math.max(0, seconds) + 0.5);

export function draw(p, { x, y, w, h, color }, sample) {
  let d = "";
  for (let i = 0; i <= 40; i++) d += (i ? "L" : "M") + round(x + w * i / 40) + " " + round(y + h * (1 - sample(i / 40)));
  p.trace(d, color, 2);
}
