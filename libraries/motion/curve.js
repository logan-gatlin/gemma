import { equalValues, number, ui } from "@gemma/core";
import * as board from "./curve-board.js";
import { keypad } from "./keypad.js";
import * as curve from "./keys.js";

const stretchOf = ({ keys, selected }) => Math.min(selected, keys.length - 2);

function arms(settings) {
  const { keys, selected } = settings, stretch = stretchOf(settings);
  return [[selected, "in"], [selected, "out"], [stretch, "out"], [stretch + 1, "in"]]
    .filter(([key, side], i, all) => curve.active(keys, key, side) && all.findIndex(([k, s]) => k === key && s === side) === i)
    .map(([key, side]) => {
      const { at, value } = keys[key], [time, level] = curve.arm(keys, key, side);
      return { key, side, from: [at, value], to: [at + time, value + level] };
    });
}
const stretches = keys => keys.slice(1).map((_, i) => ({ shape: keys[i].shape ?? "bezier", points: curve.points(keys, i) }));

function grip(settings, press) {
  const { keys } = settings;
  let held = null, near = Infinity;
  const reach = (part, place, limit) => {
    const [x, y] = board.place(place), distance = Math.hypot(x - press[0], y - press[1]);
    if (distance <= limit && distance < near) [held, near] = [part, distance];
  };
  keys.forEach(({ at, value }, key) => reach({ key }, [at, value], 11));
  for (const { key, side, to } of arms(settings)) reach({ key, side }, to, 10);
  if (held) return held;
  const { distance, time } = board.nearest(stretches(keys), press);
  return distance <= 9 ? { time: Math.max(0, Math.min(1, Math.round(time * 1000) / 1000)) } : null;
}

function changes(config, next) {
  return Object.fromEntries(Object.entries(next).filter(([key, value]) => !equalValues(value, config[key])));
}
const pick = (options, x) => options[Math.min(options.length - 1, Math.floor(x * options.length))];

export default {
  name: "Curve", accent: "#ffb45c",
  description: "Drag points to shape a curve that maps position to value",
  tags: ["keyframes", "animation", "animate", "easing", "ease", "envelope", "bezier", "spline", "interpolate", "tween",
    "ramp", "graph", "automation", "overshoot", "settle", "hold", "step", "linear", "key", "point"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.4 13.4C9.6 13.4 8.4 4.6 13.6 4.6"/>
    <path d="M2.7 11.7h3.4v3.4H2.7ZM11.9 2.9h3.4v3.4h-3.4Z" fill="currentColor" stroke="none"/>
  </svg>`,
  config: {
    keys: [
      { at: 0, value: 0, shape: "bezier" },
      { at: 1, value: 1, shape: "bezier" },
    ],
    selected: 1,
  },
  inputs: { position: number() },
  outputs: { value: number() },
  validate({ config: { keys, selected } }) {
    const reason = curve.flaw(keys);
    if (reason) throw RangeError(reason);
    if (!Number.isInteger(selected) || selected < 0 || selected >= keys.length) throw RangeError("selected must be one of the keys");
  },
  execute({ inputs: { position }, config: { keys } }) {
    return { value: position === null ? null : curve.sample(keys, position) };
  },
  actions: {
    edit({ config, start, from, dx, dy, shift }) {
      const { width, height, time, unit } = board;
      const held = grip(start, [from.x * width, from.y * height]);
      if (!held) return {};
      const fine = shift && !held.side ? 0.1 : 1;
      const way = [dx * width / time * fine, -dy * height / unit * fine];
      const detent = fine === 1 ? 3 / unit : 0;
      let { keys, selected } = start;
      if (held.side) {
        keys = curve.bend(keys, held.key, held.side, way, {
          detent, aspect: time / unit, least: 15 / unit, linked: shift, current: config.keys,
        });
      } else {
        selected = held.key;
        if (selected === undefined) {
          const added = curve.insert(keys, held.time);
          if (added.index === null) return {};
          keys = added.keys;
          selected = added.index;
        }
        keys = curve.move(keys, selected, way, { detent });
      }
      return changes(config, { keys, selected });
    },
    nudge({ config, data: { dx, dy }, shift }) {
      const step = shift ? 0.001 : 0.01;
      return changes(config, { keys: curve.move(config.keys, config.selected, [dx * step, dy * step]) });
    },
    shape({ config, x }) {
      return changes(config, { keys: curve.reshape(config.keys, stretchOf(config), pick(curve.forms, x)) });
    },
    add({ config }) {
      const { keys } = config, i = stretchOf(config), time = Math.round((keys[i].at + keys[i + 1].at) * 500) / 1000;
      const added = curve.insert(keys, time);
      return added.index === null ? {} : { keys: added.keys, selected: added.index };
    },
    remove({ config, x, y, data }) {
      const { keys, selected } = config;
      if (keys.length <= 2) return {};
      let index = selected;
      if (data?.atPointer) {
        const hit = grip(config, [x * board.width, y * board.height]);
        if (hit?.key == null || hit.side) return {};
        index = hit.key;
      }
      return changes(config, {
        keys: curve.remove(keys, index),
        selected: index > selected ? selected : Math.max(0, selected - 1),
      });
    },
  },
  display(context) {
    const { config, ports } = context, { keys, selected } = config, stretch = stretchOf(config);
    const [from, to] = curve.span(keys, selected);
    const position = ports.position.value, value = context.output("value");
    return [
      ui.column([
        board.passage(position, value),
        board.wireBoard({
          keys, selected, stretch, stretches: stretches(keys), arms: arms(config), position, value,
        }, ui.action("edit"), ui.action("remove", { atPointer: true })),
        board.foot(),
      ], { gap: "joined" }),
      ui.row([
        ui.number("selected", { format: "integer", min: 0, max: keys.length - 1, label: "Point" }),
        ui.number("keys", { path: [selected, "at"], label: "X", min: from, max: to, step: 0.01 }),
        ui.number("keys", { path: [selected, "value"], label: "Y", min: curve.low, max: curve.high, step: 0.01 }),
      ], { gap: "joined" }),
      keypad(config, stretch),
    ];
  },
};
