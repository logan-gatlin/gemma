import { gp, type Handler, type Vector2, delta, all, type Span, type Seconds, type Percent } from "@gemma/core";
import { canvas, field, moved, plate } from "@gemma/ui";
import { controlDrag, clamp, filled, grid, internal } from "@gemma/core/internal.ts";
import { Button } from "./transport.ts";

const width = 236, height = 124, lane = 58, plateau = 34, left = 13, top = 18, bottom = height - 16, tall = bottom - top;
const middle = 0.2, farthest = 0.96;
const times = ["attack", "decay", "release"] as const, names = ["attack", "decay", "sustain", "release"] as const;
type Name = typeof names[number];
type Stage = "idle" | Name;
interface Phase { readonly stage: Stage; readonly level: number; readonly from?: number }

const idle: Phase = { stage: "idle", level: 0 }, held: readonly Stage[] = ["attack", "decay", "sustain"];
const stretch = (seconds: number) => seconds / (seconds + middle);

function run({ stage, level, from = 0 }: Phase, { attack, decay, sustain: low, release }: Record<Name, number>, time: number): Phase {
  const spent = (need: number) => {
    const enough = !(time < need - 1e-9);
    time -= need;
    return enough;
  };
  if (stage === "attack") {
    if (!spent((1 - level) * attack)) return { stage, level: 1 + time / attack };
    [stage, level] = ["decay", 1];
  }
  if (stage === "decay") {
    if (level > low && !spent((level - low) * decay / (1 - low))) return { stage, level: low - time * (1 - low) / decay };
    stage = "sustain";
  }
  if (stage === "sustain") return { stage, level: low };
  if (stage === "release" && from > 0 && !spent(level / from * release)) return { stage, level: -time * from / release, from };
  return idle;
}

function advance(state: Phase, on: boolean, values: Record<Name, number>, time: number): Phase {
  const now = run(state, values, time), { stage, level } = now;
  return on === held.includes(stage) ? now : run({ stage: on ? "attack" : "release", level, from: level }, values, 0);
}

function corners(values: Record<Name, number>): Record<"start" | Name, Vector2> {
  const [a, d, r] = times.map(name => lane * stretch(values[name])), x = [left, left + a, left + a + d];
  const y = (n: number) => bottom - tall * n, low = y(values.sustain);
  return { start: [x[0], bottom], attack: [x[1], top], decay: [x[2], low], sustain: [x[2] + plateau, low], release: [x[2] + plateau + r, bottom] };
}

function bead({ stage, level = 0, from = 0 }: Partial<Phase>, { start, attack, decay, sustain, release }: ReturnType<typeof corners>): Vector2 {
  const y = bottom - tall * level, between = ([a]: Vector2, [b]: Vector2, share: number) => a + (b - a) * clamp(share), low = (bottom - decay[1]) / tall;
  if (stage === "attack") return [between(start, attack, level), y];
  if (stage === "decay") return [between(attack, decay, (1 - level) / (1 - low)), y];
  return stage === "sustain" ? [(decay[0] + sustain[0]) / 2, y] : [between(sustain, release, 1 - level / from), y];
}

function screen(values: Record<Name, number | null>, state: Partial<Phase>) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    grid(p, left, top, width - left, bottom, 6);
    if (!filled(values)) return void p.show(null, 0, 0, width, height);
    const at = corners(values), line = gp.trail(Object.values(at));
    p.path(line + "Z", { fill: "cable", opacity: 0.12 });
    p.path(line, { stroke: "cable", width: 2.2, glow: 3 });
    if (state.stage && state.stage !== "idle") {
      const [x, y] = bead(state, at);
      p.path([[x, y], [x, bottom]], { stroke: "bright", opacity: 0.5 });
      p.circle(x, y, 4, "bright");
    }
    for (const name of times) {
      const from = stretch(values[name]), cursor = name === "decay" ? "grab" : "ew-resize";
      const onDrag: Handler = controlDrag(name === "decay" ? [name, "sustain"] : name, ({ dx, dy }) => {
        const share = Math.max(0, Math.min(Math.max(from, farthest), from + dx / lane));
        return {
          [name]: dx ? Number((middle * share / (1 - share)).toPrecision(4)) : values[name],
          ...name === "decay" && { sustain: moved(values.sustain, -dy, 1 / tall, { min: 0, max: 1 }) },
        };
      });
      const [x, y] = at[name], grip = name === "decay" && y < top + 18 ? Math.max(x, at.attack[0] + 20) : x;
      p.circle(grip, y, 7, { fill: "handle", color: "hand", cursor, onDrag });
      p.circle(grip, y, 11, { cursor, onDrag });
    }
  }).ports({ output: "value" });
}

type Row = {
  /** Rises when this turns on, and falls when it turns off. */
  start?: boolean | null;
  /** How long it takes to rise to 1, in seconds. */
  attack: Seconds<0> | null;
  /** How long it takes to sink from 1 to the held level, in seconds. */
  decay: Seconds<0> | null;
  /** The level it holds while Start stays on, from 0 to 1. */
  sustain: Percent & Span<0, 1> | null;
  /** How long it takes to fall to 0 after Start turns off, in seconds. */
  release: Seconds<0> | null;
};

type Result = {
  /** The rising and falling number, from 0 to 1. */
  value: number | null;
};

export default class Envelope {
  static meta = {
    name: "Envelope", accent: "#7bbcff",
    description: "Rise when Start goes on, stay while it is on, and fall when it goes off",
    tags: ["trigger", "play once", "animate in", "transition", "start", "adsr", "attack", "decay", "sustain", "release", "gate", "note", "fade in", "fade out", "synth", "shape", "volume"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 15 5.4 3l3 5.4h4L16.2 15"/>
    </svg>`,
  };
  static [internal] = { starts: "start" };
  button = new Button();
  private stages: Phase[] = [];
  attack: Seconds<0> = 0.1;
  decay: Seconds<0> = 0.2;
  sustain: Percent & Span<0, 1> = 0.6;
  release: Seconds<0> = 0.5;

  execute(given: readonly Row[]): Result[] {
    const down = this.button.read() || this.button.down;
    this.stages.length = given.length;
    return given.map(({ start, ...values }, i) => {
      if (!filled(values)) {
        this.stages[i] = idle;
        return { value: null };
      }
      const previous = this.stages[i] ?? idle, on = !!start || down;
      const next = advance(previous, on, values, previous.stage === (on ? "sustain" : "idle") ? 0 : delta());
      this.stages[i] = next;
      return { value: next.level };
    });
  }

  display({ start, ...values }: Row) {
    return plate(screen(values, this.stages[all<Envelope>().index] ?? idle), this.button.key("start", start, width), ...names.map(name => field(name)));
  }
}
