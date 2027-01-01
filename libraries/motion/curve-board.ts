import { gp, type Handler, type Vector2 } from "@gemma/core";
import { choice, controlling } from "@gemma/core/internal.ts";
import { moved, type Pen } from "@gemma/ui";
import * as curve from "./keys.ts";

export const width = 364, height = 232;
const left = 28, time = width - 2 * left, unit = 84, zero = 172, top = 36, bottom = 224, rim = 6, edge = 18;
const place = ([at, value]: Vector2): Vector2 => [left + time * at, zero - unit * value];
const lcd = "#c3d1a5", frame = "#303b3d", ink = "#182f2c", soft = "#526656";

export interface Shown {
  readonly select: (i: number) => void;
  readonly keys: curve.Keys; readonly frames: number; readonly selected: number; readonly stretch: number;
  readonly progress: number | null | undefined; readonly value: number | null | undefined;
}

function pulled(keys: curve.Keys, index: number, { frames, select }: Shown): Handler {
  const { at, value } = keys[index];
  return controlling("keys", ({ dx, dy }) => {
    select(index);
    const x = dx ? curve.snap(keys, index, at + dx / time, frames) : at;
    const y = moved(value, -dy, 1 / unit, { stops: [0, 1] });
    return { keys: curve.move(keys, index, [x, y], frames) };
  });
}

function added(shown: Shown): Handler {
  const scale = shown.frames || 1000;
  return controlling("keys", by => {
    const at = Math.round(scale * (by.from.x - left) / time) / scale;
    const { keys, index } = curve.insert(shown.keys, Math.max(0, Math.min(1, at)));
    if (index !== null) return pulled(keys, index, shown)(by);
  });
}

function without({ keys, selected, select }: Shown, index: number) {
  return controlling("keys", () => {
    if (keys.length <= 2) return;
    if (index <= selected) select(Math.max(0, selected - 1));
    return { keys: curve.remove(keys, index) };
  });
}

function arms({ keys, selected, stretch }: Shown) {
  return ([[selected, "in"], [selected, "out"], [stretch, "out"], [stretch + 1, "in"]] as const)
    .filter(([key, side], i, all) => curve.active(keys, key, side) && all.findIndex(([k, s]) => k === key && s === side) === i)
    .map(([key, side]) => {
      const { at, value } = keys[key], [ahead, level] = curve.arm(keys, key, side), sets = controlling("keys", ({ dx, dy }) => ({
        keys: dx || dy ? curve.bend(keys, key, side, [moved(ahead, dx, 1 / time), moved(level, -dy, 1 / unit, { stops: [0] })], time / unit, 15 / unit) : keys,
      }));
      return { from: place([at, value]), to: place([at + ahead, value + level]), sets, level: { keys: curve.align(keys, key, side, time / unit) } };
    });
}

function sheet(p: Pen, frames: number) {
  p.rect(0, 0, width, height, { fill: frame, radius: 7 });
  p.rect(rim - 1, rim - 1, width - 2 * rim + 2, height - rim - 7, "#1b2525");
  p.rect(rim, rim, width - 2 * rim, top - rim, ["#90a07f", lcd]);
  p.rect(rim, top - 1, width - 2 * rim, bottom - top + 1, lcd);
  p.path([[rim, top], [width - rim, top]], { stroke: ink });
  let grid = "", ticks = "";
  const count = frames || 20, step = Math.max(1, Math.ceil(count / 40));
  for (let i = 0; i <= count; i += step) {
    const x = left + time * i / count, r = i % (5 * step) ? 2 : 4;
    for (let j = -5; j <= 15; j++) grid += `M${gp.point([x, zero - unit * j / 10])}h0.4`;
    ticks += `M${gp.point([x, zero - r])}v${2 * r}`;
  }
  for (let j = -5; j <= 15; j++) ticks += `M${gp.point([left - 2, zero - unit * j / 10])}h4`;
  p.path(grid, { stroke: "#536c5b88" });
  p.path(ticks, { stroke: soft });
  p.path(`M${left} ${top + 2}V${bottom - 1}M${edge} ${zero}H${width - edge}`, { stroke: "#415948", width: 1.2 });
  p.path(`M${left} ${zero - unit}H${width - left}V${zero}`, { stroke: "#60735d88" });
  for (const [text, x, y] of [["0", 12, zero - 10], ["1", 12, zero - unit - 10], [frames ? "" : "1", width - 12, zero + 12]] as const) p.show(text, x, y, undefined, undefined, { size: 11 });
}

export function board(p: Pen, shown: Shown) {
  const { keys, selected, stretch, progress, value } = shown, pins = keys.map(({ at, value }) => place([at, value])), handles = arms(shown);
  const figure = { size: 16, align: "end", color: ink } as const, middle = width / 2, tip = middle + 6;
  sheet(p, shown.frames);
  if (shown.frames) {
    const step = Math.ceil(shown.frames / 6);
    for (let f = 0; f <= shown.frames; f += step) p.show(String(f), left + f * time / shown.frames, 216, undefined, undefined, { size: 11, color: soft });
  }
  p.show(progress != null && shown.frames ? Math.round(progress * shown.frames * 100) / 100 : progress, 14, 8, middle - 33, 26, figure);
  p.path(`M${tip - 12} 21h12m-5 -5l5 5l-5 5`, { stroke: ink, width: 1.5 });
  p.show(value, middle + 19, 8, middle - 33, 26, figure);

  for (const { from, to } of handles) p.path([from, to], { stroke: "#53695a", width: 1.4 });
  const line = (way: string, chosen = false) => p.path(way, { stroke: ink, width: chosen ? 3.8 : 1.6, cursor: "DragCopy", onDrag: added(shown) });
  line(gp.trail([[edge, pins[0][1]], pins[0]]));
  line(gp.trail([pins[pins.length - 1], [width - edge, pins[pins.length - 1][1]]]));
  keys.slice(1).forEach((_, i) => {
    const { shape = "Bezier" } = keys[i], [a, b, c, d] = curve.points(keys, i).map(place);
    line("M" + gp.point(a) + (shape === "Hold" ? `H${d[0]}` : shape === "Linear" ? "L" + gp.point(d) : "C" + [b, c, d].map(gp.point).join(" ")), i === stretch);
    if (shape !== "Hold") return;
    let steps = "";
    for (let y = Math.min(a[1], d[1]) + 4; y < Math.max(a[1], d[1]) - 3; y += 5) steps += `M${gp.point([d[0], y])}v1.5`;
    if (steps) p.path(steps, { stroke: soft, width: 1.3 });
  });

  for (const { to: [x, y], sets, level } of handles)
    p.rect(x - 4, y - 4, 8, 8, { fill: lcd, stroke: ink, width: 1.6 }), p.circle(x, y, 9, { cursor: "grab", onDrag: sets, onRightPress: level });
  pins.forEach(([x, y], i) => {
    if (i === selected) p.circle(x, y, 9, { fill: lcd, stroke: ink, width: 2 });
    p.circle(x, y, 5.7, { fill: ink, stroke: lcd });
    p.circle(x, y, 11, { cursor: "grab", onDrag: pulled(keys, i, shown), onRightPress: without(shown, i) });
  });

  if (progress == null) return;
  const hair = Math.max(edge + 5, Math.min(width - edge - 5, left + time * progress));
  p.path([[hair, top + 1], [hair, bottom - 1]], { stroke: "#a13729", width: 1.2 });
  if (value != null) p.circle(hair, place([0, value])[1], 4.8, { fill: "#de492e", stroke: "#6d1509" });
}

const cross = 108, arm = 17, ways = [[0, 1], [1, 0], [0, -1], [-1, 0]] as const;
export function keypad(p: Pen, shown: Shown) {
  const { keys, selected, stretch, frames, select } = shown;
  const high = (cross - 12) / 2, x = width - cross / 2, y = 44 + cross / 2, { at, value } = keys[selected];
  p.show(curve.formOf(keys, stretch), 0, 0, width, 34, { type: choice(...curve.forms), onPress: ({ value }) => ({ keys: curve.reshape(keys, stretch, value) }) });
  const [a, b] = keys.slice(stretch), scale = frames || 1000, next = curve.insert(keys, Math.round((a.at + b.at) * scale / 2) / scale);
  p.show("Add point", 0, 44, width - cross - 12, high, { fill: "key", onPress: next.index !== null && (() => { select(next.index); return { keys: next.keys }; }) });
  p.show("Remove point", 0, 44 + high + 12, width - cross - 12, high, { fill: "key", onPress: keys.length > 2 && without(shown, selected) });
  p.circle(x, y, cross / 2, "hole");
  const turned = ([dx, dy]: Vector2) => (along: number, side: number): Vector2 => [x + dx * along + dy * side, y - dy * along + dx * side];
  p.path(gp.trail(ways.flatMap(way => [[arm, -arm], [48, -arm], [48, arm]].map(([along, side]) => turned(way)(along, side))), true), { fill: "handle", lift: 2 });
  p.circle(x, y, 11, ["#1a2023", "#4a555a"]);
  for (const way of ways) {
    const [dx, dy] = way, point = turned(way), moves = curve.nudge(keys, selected, { dx, dy }, frames)[selected], free = moves.at !== at || moves.value !== value;
    p.path([point(41, 0), point(30, 7), point(30, -7), point(41, 0)], { fill: free ? "#f6eedb" : "#7b868a" });
    p.path(gp.trail([point(0, 0), point(arm, -arm), point(48, -arm), point(48, arm), point(arm, arm)], true), { fill: "#ffffff00", onPress: free && (({ shift }) => ({ keys: curve.nudge(keys, selected, { dx, dy }, frames, shift ? 0.001 : 0.01) })) });
  }
}

export function speedometer(p: Pen, { keys, stretch, frames, progress }: Shown) {
  const color = "#a13d26", mid = 57, factor = frames || 1;
  const lines = keys.slice(1).map(({ at }, i) => {
    const start = keys[i].at, length = at - start, steps = Math.ceil(time * length);
    return Array.from({ length: steps + 1 }, (_, k) => [start + length * k / steps, curve.velocity(keys, i, k / steps) / factor] as const);
  });
  let peak = 0;
  for (const line of lines) for (const [, speed] of line) if (Math.abs(speed) < 1e8) peak = Math.max(peak, Math.abs(speed));
  peak ||= 1;
  p.rect(0, 0, width, 114, { fill: frame, radius: 7 });
  p.rect(rim, rim, width - 2 * rim, 114 - 2 * rim, lcd);
  p.path(`M${left} 10V104M${left - 8} ${mid}H${width - left + 8}`, { stroke: soft });
  p.show("0", 16, mid, undefined, undefined, { color: soft, size: 11 });
  for (const { at } of keys) p.path(`M${left + time * at} 11V103`, { stroke: "#536c5b55" });
  for (const sign of [-1, 1]) {
    const y = mid - sign * 43 - 7;
    p.show(String(Number((sign * peak).toPrecision(3))), 10, y, 54, 14, { color: soft, size: 10, align: "start" });
  }
  lines.forEach((line, i) => {
    const points = line.map(([at, v]): Vector2 => [left + time * at, mid - 43 * Math.max(-1, Math.min(1, v / peak))]);
    p.path(points, { stroke: color, width: i === stretch ? 2.8 : 1.5 });
  });
  if (progress != null && progress >= 0 && progress <= 1) p.path(`M${left + time * progress} 10V104`, { stroke: ink });
}
