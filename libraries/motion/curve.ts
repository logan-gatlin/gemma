import { input, node, number, output, setting } from "@gemma/core";
import { dense } from "@gemma/core/internal.ts";
import { canvas, field, plate, row } from "@gemma/ui";
import { board, height, keypad, width } from "./curve-board.ts";
import * as curve from "./keys.ts";

export default node({
  name: "Curve", accent: "#ffb45c",
  description: "Drag points to shape a curve that maps progress to value",
  tags: ["keyframes", "easing", "ease", "envelope", "bezier", "spline", "interpolate", "tween", "animate", "ramp", "graph", "animation",
    "automation", "overshoot", "settle", "hold", "step", "linear", "key", "point", "speed up", "slow down"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.4 13.4C9.6 13.4 8.4 4.6 13.6 4.6"/>
    <path d="M2.7 11.7h3.4v3.4H2.7ZM11.9 2.9h3.4v3.4h-3.4Z" fill="currentColor" stroke="none"/>
  </svg>`,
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
  display({ keys: points, selected: wanted, progress }, { value }) {
    const keys = dense(points), selected = Math.min(Math.floor(wanted), keys.length - 1), shown = { keys, selected, stretch: Math.min(selected, keys.length - 2), progress, value }, [min, max] = curve.span(keys, selected);
    return plate(
      canvas(width, height, p => board(p, shown)).ports({ input: "progress", output: "value", at: 21 / height }),
      row(
        field("selected", { label: "Point", max: keys.length - 1 }).width(116),
        field(`keys.${selected}.at`, { label: "X", min, max, step: 0.01 }).width(117),
        field(`keys.${selected}.value`, { label: "Y", min: curve.low, max: curve.high, step: 0.01 }).width(117),
      ),
      canvas(width, 152, p => keypad(p, shown)),
    );
  },
});
