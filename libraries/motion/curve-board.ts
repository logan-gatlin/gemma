import { choice, gp, type Pull, type Sets, type Vector2 } from "@gemma/core";
import { moved, type Pen } from "@gemma/ui";
import * as curve from "./keys.ts";

export const width = 364, height = 232;
const left = 28, time = width - 2 * left, unit = 84, zero = 172, top = 36, bottom = 224, rim = 6, edge = 18;
const place = ([at, value]: Vector2): Vector2 => [left + time * at, zero - unit * value];
const lcd = "#c3d1a5", frame = "#303b3d", ink = "#182f2c", soft = "#526656";

export interface Shown {
  readonly keys: curve.Keys; readonly selected: number; readonly stretch: number;
  readonly progress: number | null | undefined; readonly value: number | null | undefined;
}

function pulled(keys: curve.Keys, index: number): Sets {
  const { at, value } = keys[index];
  return { keys: ({ dx, dy }) => curve.move(keys, index, [moved(at, dx, 1 / time), moved(value, -dy, 1 / unit, { stops: [0, 1] })]), selected: index };
}

function added(keys: curve.Keys): Sets {
  const start = ({ from }: Pull) => curve.insert(keys, Math.round(1000 * (from.x - left) / time) / 1000);
  return {
    keys(pull) {
      const { keys, index } = start(pull);
      return index === null ? undefined : (pulled(keys, index).keys as (pull: Pull) => unknown)(pull);
    },
    selected: pull => start(pull).index ?? undefined,
  };
}

export const without = (keys: curve.Keys, index: number, selected: number): Sets => keys.length <= 2 ? {}
  : { keys: curve.remove(keys, index), selected: index > selected ? selected : Math.max(0, selected - 1) };

function arms({ keys, selected, stretch }: Shown) {
  return ([[selected, "in"], [selected, "out"], [stretch, "out"], [stretch + 1, "in"]] as const)
    .filter(([key, side], i, all) => curve.active(keys, key, side) && all.findIndex(([k, s]) => k === key && s === side) === i)
    .map(([key, side]) => {
      const { at, value } = keys[key], [ahead, level] = curve.arm(keys, key, side), sets: Sets = {
        keys: ({ dx, dy }) => dx || dy ? curve.bend(keys, key, side, [moved(ahead, dx, 1 / time), moved(level, -dy, 1 / unit, { stops: [0] })], time / unit, 15 / unit) : undefined,
      };
      return { from: place([at, value]), to: place([at + ahead, value + level]), sets, level: { keys: curve.align(keys, key, side, time / unit) } };
    });
}

function sheet(p: Pen) {
  p.rect(0, 0, width, height, { fill: frame, radius: 7 });
  p.rect(rim - 1, rim - 1, width - 2 * rim + 2, height - rim - 7, "#1b2525");
  p.rect(rim, rim, width - 2 * rim, top - rim, ["#90a07f", lcd]);
  p.rect(rim, top - 1, width - 2 * rim, bottom - top + 1, lcd);
  p.path([[rim, top], [width - rim, top]], { stroke: ink });
  let grid = "", ticks = "";
  for (let i = 0; i <= 20; i++) {
    const x = left + time * i / 20, r = i % 5 ? 2 : 4;
    for (let j = -5; j <= 15; j++) grid += `M${gp.point([x, zero - unit * j / 10])}h0.4`;
    ticks += `M${gp.point([x, zero - r])}v${2 * r}`;
  }
  for (let j = -5; j <= 15; j++) ticks += `M${gp.point([left - 2, zero - unit * j / 10])}h4`;
  p.path(grid, { stroke: "#536c5b88" });
  p.path(ticks, { stroke: soft });
  p.path(`M${left} ${top + 2}V${bottom - 1}M${edge} ${zero}H${width - edge}`, { stroke: "#415948", width: 1.2 });
  p.path(`M${left} ${zero - unit}H${width - left}V${zero}`, { stroke: "#60735d88" });
  for (const [text, x, y] of [["0", 12, zero - 10], ["1", 12, zero - unit - 10], ["1", width - 12, zero + 12]] as const) p.show(text, x, y, undefined, undefined, { size: 11 });
}

export function board(p: Pen, shown: Shown) {
  const { keys, selected, stretch, progress, value } = shown, pins = keys.map(({ at, value }) => place([at, value])), handles = arms(shown);
  const figure = { size: 16, align: "end", color: ink } as const, middle = width / 2, tip = middle + 6;
  sheet(p);
  p.show(progress, 14, 8, middle - 33, 26, figure);
  p.path(`M${tip - 12} 21h12m-5 -5l5 5l-5 5`, { stroke: ink, width: 1.5 });
  p.show(value, middle + 19, 8, middle - 33, 26, figure);

  for (const { from, to } of handles) p.path([from, to], { stroke: "#53695a", width: 1.4 });
  const line = (way: string, chosen = false) => p.path(way, { stroke: ink, width: chosen ? 3.8 : 1.6, cursor: "DragCopy", onDrag: added(keys) });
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
    p.circle(x, y, 11, { cursor: "grab", onDrag: pulled(keys, i), onRightPress: without(keys, i, selected) });
  });

  if (progress == null) return;
  const hair = Math.max(edge + 5, Math.min(width - edge - 5, left + time * progress));
  p.path([[hair, top + 1], [hair, bottom - 1]], { stroke: "#a13729", width: 1.2 });
  if (value != null) p.circle(hair, place([0, value])[1], 4.8, { fill: "#de492e", stroke: "#6d1509" });
}

const cross = 108, arm = 17, ways = [[0, 1], [1, 0], [0, -1], [-1, 0]] as const;
export function keypad(p: Pen, { keys, selected, stretch }: Shown) {
  const high = (cross - 12) / 2, x = width - cross / 2, y = 44 + cross / 2, { at, value } = keys[selected];
  p.show(curve.formOf(keys, stretch), 0, 0, width, 34, { type: choice(...curve.forms), onPress: { keys: ({ value }) => curve.reshape(keys, stretch, value) } });
  const [a, b] = keys.slice(stretch), next = curve.insert(keys, Math.round((a.at + b.at) * 500) / 1000);
  p.show("Add point", 0, 44, width - cross - 12, high, { fill: "key", onPress: next.index !== null && { keys: next.keys, selected: next.index } });
  p.show("Remove point", 0, 44 + high + 12, width - cross - 12, high, { fill: "key", onPress: keys.length > 2 && without(keys, selected, selected) });
  p.circle(x, y, cross / 2, "hole");
  const turned = ([dx, dy]: Vector2) => (along: number, side: number): Vector2 => [x + dx * along + dy * side, y - dy * along + dx * side];
  p.path(gp.trail(ways.flatMap(way => [[arm, -arm], [48, -arm], [48, arm]].map(([along, side]) => turned(way)(along, side))), true), { fill: "handle", lift: 2 });
  p.circle(x, y, 11, ["#1a2023", "#4a555a"]);
  for (const way of ways) {
    const [dx, dy] = way, point = turned(way), moves = curve.nudge(keys, selected, { dx, dy })[selected], free = moves.at !== at || moves.value !== value;
    p.path([point(41, 0), point(30, 7), point(30, -7), point(41, 0)], { fill: free ? "#f6eedb" : "#7b868a" });
    p.path(gp.trail([point(0, 0), point(arm, -arm), point(48, -arm), point(48, arm), point(arm, arm)], true), { fill: "#ffffff00", onPress: free && { keys: ({ shift }) => curve.nudge(keys, selected, { dx, dy }, shift ? 0.001 : 0.01) } });
  }
}
