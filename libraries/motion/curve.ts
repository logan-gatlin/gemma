import { dense, all, type Range, type Step, type Vector2 } from "@gemma/core";
import { number } from "@gemma/core/internal.ts";
import { canvas, field, plate, row } from "@gemma/ui";
import { board, height, keypad, speedometer, width } from "./curve-board.ts";
import * as curve from "./keys.ts";

function problem(keys: readonly { readonly at: number }[]) {
  if (keys.length < 2) return "A curve needs two keys";
  if (keys.some(({ at }, i) => i && at <= keys[i - 1].at)) return "Each key needs a later time than the one before it";
}

type Row = {
  /** Where along the curve to read, from 0 to 1. */
  progress: number | null;
  /** The length of the ruler in frames, or zero to use 0 to 1. */
  frames: Range<0, 1000> & Step<1> | null;
};

type Result = {
  /** How high the curve is there. */
  value: number | null;
};

export default class Curve {
  static meta = {
    name: "Curve", accent: "#ffb45c",
    description: "Drag points to shape a curve that maps progress to value",
    tags: ["keyframes", "easing", "ease", "envelope", "bezier", "spline", "interpolate", "tween", "animate", "ramp", "graph", "animation",
      "automation", "overshoot", "settle", "hold", "step", "linear", "key", "point", "speed up", "slow down", "speed graph", "frames", "velocity"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M4.4 13.4C9.6 13.4 8.4 4.6 13.6 4.6"/>
      <path d="M2.7 11.7h3.4v3.4H2.7ZM11.9 2.9h3.4v3.4h-3.4Z" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  keys: readonly ({ at: Range<0, 1>; value: Range<-0.5, 1.5>; shape?: "Hold" | "Linear" | "Bezier"; in?: Vector2; out?: Vector2 })[] = [{ at: 0, value: 0, shape: "Bezier" }, { at: 1, value: 1, shape: "Bezier" }];
  selected: Range<0> & Step<1> = 1;
  speed = false;
  frames: Range<0, 1000> & Step<1> = 0;

  execute(given: readonly Row[]): Result[] {
    const keys = dense(this.keys), fault = problem(keys);
    if (fault) throw fault;
    return given.map(({ progress }) => ({ value: progress === null ? null : curve.sample(keys, progress) }));
  }

  display({ progress, frames: length }: Row) {
    const { outputs, index } = all<Curve>(), value = outputs[index]?.value;
    const keys = dense(this.keys), { selected: wanted, speed } = this;
    const select = (i: number) => { this.selected = i; };
    if (problem(keys)) return plate(field("progress").ports({ output: "value" }), field("frames"));
    const frames = Math.round(length ?? 0);
    const selected = Math.min(Math.floor(wanted), keys.length - 1), shown = { keys, select, frames, selected, stretch: Math.min(selected, keys.length - 2), progress, value }, [min, max] = curve.span(keys, selected);
    return plate(
      canvas(width, height, p => board(p, shown)).ports({ input: "progress", output: "value", at: 21 / height }),
      speed && canvas(width, 114, p => speedometer(p, shown)),
      row(
        field("selected", { label: "Point", max: keys.length - 1 }).width(116),
        frames ? canvas(117, 28, p => p.show(Math.round(keys[selected].at * frames), 0, 0, 117, 28, {
          id: "at", type: number({ min: 0, max: frames, step: 1, unit: "f" }),
          onPress: ({ value }) => ({ keys: curve.move(keys, selected, [value / frames, keys[selected].value], frames) }),
        })) : field(`keys.${selected}.at`, { label: "X", min, max, step: 0.001 }).width(117),
        field(`keys.${selected}.value`, { label: "Y", min: curve.low, max: curve.high, step: 0.01 }).width(117),
      ),
      row(field("frames").width(185), field("speed").width(172)),
      canvas(width, 152, p => keypad(p, shown)),
    );
  }
}
