import { input, node, number, output, ui, type Vector2, setting } from "@gemma/core";
import { dense, clamp } from "@gemma/core/internal.ts";
import * as board from "./curve-board.ts";
import { keypad } from "./keypad.ts";
import * as curve from "./keys.ts";

interface Settings { readonly keys: curve.Keys; readonly selected: number }
type Held = { readonly key: number; readonly side?: curve.Side } | { readonly time: number; readonly key?: undefined; readonly side?: undefined };

const chosen = ({ keys, selected }: Settings) => Math.min(Math.floor(selected), keys.length - 1);
const stretchOf = (settings: Settings) => Math.min(chosen(settings), settings.keys.length - 2);

function arms(settings: Settings) {
  const { keys } = settings, selected = chosen(settings), stretch = stretchOf(settings);
  return ([[selected, "in"], [selected, "out"], [stretch, "out"], [stretch + 1, "in"]] as const)
    .filter(([key, side], i, all) => curve.active(keys, key, side) && all.findIndex(([k, s]) => k === key && s === side) === i)
    .map(([key, side]) => {
      const { at, value } = keys[key], [time, level] = curve.arm(keys, key, side);
      return { key, side, from: [at, value], to: [at + time, value + level] } as const;
    });
}
const stretches = (keys: curve.Keys) => keys.slice(1).map((_, i) => ({ shape: keys[i].shape ?? "Bezier", points: curve.points(keys, i) }));

function grip(settings: Settings, press: Vector2) {
  const { keys } = settings;
  let held = null as Held | null, near = Infinity;
  const reach = (part: Held, place: Vector2, limit: number) => {
    const [x, y] = board.place(place), distance = Math.hypot(x - press[0], y - press[1]);
    if (distance <= limit && distance < near) [held, near] = [part, distance];
  };
  keys.forEach(({ at, value }, key) => reach({ key }, [at, value], 11));
  for (const { key, side, to } of arms(settings)) reach({ key, side }, to, 10);
  if (held) return held;
  const { distance, time } = board.nearest(stretches(keys), press);
  return distance <= 9 ? { time: clamp(Math.round(time * 1000) / 1000) } : null;
}

const without = ({ keys, selected }: Settings, index: number) => keys.length <= 2 ? {}
  : { keys: curve.remove(keys, index), selected: index > selected ? selected : Math.max(0, selected - 1) };

export default node({
  name: "Curve", accent: "#ffb45c",
  description: "Drag points to shape a curve that maps progress to value",
  tags: ["keyframes", "easing", "ease", "envelope", "bezier", "spline", "interpolate", "tween", "animate", "ramp", "graph", "animation",
    "automation", "overshoot", "settle", "hold", "step", "linear", "key", "point", "speed up", "slow down"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.4 13.4C9.6 13.4 8.4 4.6 13.6 4.6"/>
    <path d="M2.7 11.7h3.4v3.4H2.7ZM11.9 2.9h3.4v3.4h-3.4Z" fill="currentColor" stroke="none"/>
  </svg>`,
  types: {} as { data: { nudge: curve.Way; shape: curve.Form } },
  settings: {
    keys: setting(curve.kind, [{ at: 0, value: 0, shape: "Bezier" }, { at: 1, value: 1, shape: "Bezier" }], "", { check(keys) {
      const reason = curve.flaw(keys);
      if (reason) throw reason;
    } }),
    selected: setting(number({ min: 0, step: 1 }), 1),
  },
  inputs: { progress: input(number(), null, "Where along the curve to read, from 0 to 1.") },
  outputs: { value: output(number(), "How high the curve is there.") },
  execute({ progress, keys }) {
    return { value: progress === null ? null : curve.sample(dense(keys), progress) };
  },
  actions: {
    edit({ start, from, dx, dy, moved }) {
      const held = grip(start, [from.x, from.y]);
      if (!held) return {};
      const { time, unit } = board;
      const pull = ([at, value]: Vector2, stops: readonly number[]): Vector2 => [moved(at, dx, 1 / time), moved(value, -dy, 1 / unit, { stops })];
      if (held.side) {
        if (!dx && !dy) return {};
        return { keys: curve.bend(start.keys, held.key, held.side, pull(curve.arm(start.keys, held.key, held.side), [0]), time / unit, 15 / unit) };
      }
      const { keys, index } = held.key === undefined ? curve.insert(start.keys, held.time) : { keys: start.keys, index: held.key };
      if (index === null) return {};
      const { at, value } = keys[index];
      return { keys: curve.move(keys, index, pull([at, value], [0, 1])), selected: index };
    },
    nudge: ({ config, data, shift }) => ({ keys: curve.nudge(config.keys, chosen(config), data, shift ? 0.001 : 0.01) }),
    shape: ({ config, data }) => ({ keys: curve.reshape(config.keys, stretchOf(config), data) }),
    add({ config }) {
      const { keys } = config, i = stretchOf(config), time = Math.round((keys[i].at + keys[i + 1].at) * 500) / 1000;
      const added = curve.insert(keys, time);
      return added.index === null ? {} : { keys: added.keys, selected: added.index };
    },
    remove: ({ config }) => without(config, chosen(config)),
    tap({ config, x, y }) {
      const held = grip(config, [x, y]);
      if (held?.side) return { keys: curve.align(config.keys, held.key, held.side, board.time / board.unit) };
      return held?.key === undefined ? {} : without(config, held.key);
    },
  },
  display(context) {
    const { config, ports } = context, { keys } = config, selected = chosen(config), stretch = stretchOf(config);
    const [from, to] = curve.span(keys, selected);
    const progress = ports.progress.value, value = context.outputs.value;
    return [
      ui.column([
        board.passage(progress, value),
        board.wireBoard({
          keys, selected, stretch, stretches: stretches(keys), arms: arms(config), progress, value,
        }, ui.action("edit"), ui.action("tap")),
        board.foot(),
      ], { gap: "joined" }),
      ui.row([
        ui.number("selected", { min: 0, max: keys.length - 1, label: "Point" }),
        ui.number("keys", { path: [selected, "at"], label: "X", min: from, max: to, step: 0.01 }),
        ui.number("keys", { path: [selected, "value"], label: "Y", min: curve.low, max: curve.high, step: 0.01 }),
      ], { gap: "joined" }),
      keypad({ keys, selected, stretch }),
    ];
  },
});
