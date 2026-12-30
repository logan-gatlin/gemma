import { type Sound, type Seconds, type Percent } from "@gemma/core";
import { glide, next, ramp, stereo, type Ramp } from "@gemma/core/blocks.ts";
import { controlDrag, period, soundSpan, plugged } from "@gemma/core/internal.ts";
import { incoming, settle, type Source } from "./samples.ts";
import { canvas, field, moved, plate, steady, type Look } from "@gemma/ui";
import { seconds, viewOf } from "./timeline.ts";

const width = 288, height = 112, rim = 14, top = 14, foot = height - 24, span = width - 2 * rim, tall = foot - top;
const shortest = 0.001, longest = 60, most = 0.98;

function scope(time: number | null, feedback: number | null, sounding: boolean) {
  const color = sounding ? "cable" : "quiet", view = steady(viewOf(time ?? 0, 2));
  const grip = { cursor: "grab", onDrag: controlDrag(["delay", "feedback"], ({ dx, dy }) => ({
    delay: time === null ? undefined : moved(time, dx, view / span, { min: shortest, max: Math.min(longest, view) }),
    feedback: feedback === null ? undefined : moved(feedback, -dy, 1 / tall, { min: 0, max: most }),
  })) } satisfies Look;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, { fill: "glass", ...grip });
    seconds(p, rim, foot, span, view);
    p.path([[rim, foot - 2], [rim, top]], { stroke: color, width: 5 });
    if (time === null || feedback === null) return;
    const step = span * time / view, weight = Math.max(1, Math.min(5, 0.6 * step));
    let bars = "";
    for (let k = 2; k * step <= span + 0.5 && k < 300; k++) {
      const level = tall * feedback ** k;
      if (level < 1) break;
      bars += `M${(rim + k * step).toFixed(1)} ${foot - 1}V${(foot - level).toFixed(1)}`;
    }
    if (bars) p.path(bars, { stroke: color, width: weight });
    const x = rim + step, y = foot - Math.max(2, tall * feedback);
    p.path([[x, foot - 2], [x, y]], { stroke: plugged("delay") && plugged("feedback") ? "cable" : "hand", width: weight });
    p.circle(x, y, 7, { fill: "handle", color: "hand", ...grip });
  }).ports({ input: "sound", output: "sound" });
}

const page = 1024;
type Pages = Record<number, Float32Array>;
interface DelayLine extends Source {
  pages: Record<number, Pages>;
  at: number;
  time: Ramp;
  level: Ramp;
  from: number;
  mix: Ramp;
  quiet: number;
}

function line(last: DelayLine | undefined, rate: number) {
  const pages = last?.pages ?? {}, length = page * Math.ceil((rate * longest + 3) / page);
  let at = last?.at ?? 0;
  function get(back: number, side: number) {
    const i = at < back ? at + length - back : at - back;
    return pages[i >> 15]?.[i >> 10]?.[2 * (i % page) + side] ?? 0;
  }
  function read(time: number, side: number) {
    const n = Math.floor(time), t = time - n, a = get(n, side);
    if (!t) return a;
    const before = get(n - 1, side), b = get(n + 1, side), c = get(n + 2, side);
    return (((0.5 * (c - before) + 1.5 * (a - b)) * t + before - 2.5 * a + 2 * b - 0.5 * c) * t + 0.5 * (b - before)) * t + a;
  }
  let target: Float32Array | undefined;
  function write(left: number, right: number) {
    const index = at >> 10, offset = 2 * (at % page);
    if (!offset) target = undefined;
    if (!target) {
      const group = at >> 15, block = pages[group]?.[index];
      if (left || right || block) {
        pages[group] ??= {};
        pages[group][index] = target = block ?? stereo(page);
      }
    }
    if (target) {
      target[offset] = left;
      target[offset + 1] = right;
    }
    if (++at === length) at = 0;
  }
  return { read, write, save: () => ({ at, pages }) };
}

type Row = {
  /** The sound to repeat. */
  sound: Sound | null;
  /** How long until the next repeat, in seconds. */
  delay: Seconds<0.001, 60> | null;
  /** How loud each repeat is next to the one before, from 0 to 1. */
  feedback: Percent<0, 0.98> | null;
};

type Result = {
  /** The sound with its repeats. */
  sound: Sound | null;
};

export default class Echo {
  static meta = {
    name: "Echo", accent: "#f0a35e",
    description: "A sound and its repeats, each quieter than the one before",
    tags: ["audio", "delay", "repeat", "feedback", "slapback", "dub", "tape", "effect", "bounce", "space"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
      <path d="M2.5 15V3M7 15V6.5M11.5 15V9.8M16 15v-2.4"/>
    </svg>`,
  };
  private echoes: (DelayLine | undefined)[] = [];
  delay: Seconds<0.001, 60> = 0.3;
  feedback: Percent<0, 0.98> = 0.5;

  execute(given: readonly Row[]): Result[] {
    this.echoes.length = given.length;
    return given.map(({ sound, delay, feedback }, index) => {
      const echo = this.echoes[index];
      const input = incoming(sound, echo);
      if (!input || delay === null || feedback === null) {
        this.echoes[index] = undefined;
        return { sound: null };
      }
      if (!sound && !echo) return { sound: input.sound };
      const { rate, samples: dry } = input.sound, last = echo?.rate === rate ? echo : undefined;
      const { frames, wait } = glide(rate, period(), dry.length / 2, soundSpan(rate).live);
      const level = ramp(last?.level, feedback, frames, wait), goal = delay * rate;
      const jump = last && last.time.goal !== goal && Math.abs(last.time.value - goal) > frames / 2;
      const from = jump ? last.time.value : last?.from ?? goal, time = ramp(jump ? undefined : last?.time, goal, frames, wait);
      const mix = ramp(jump ? ramp(undefined, 0, 0) : last?.mix, 1, Math.max(frames, Math.round(0.005 * rate)), wait);
      const memory = line(last, rate), samples = stereo(dry.length / 2);
      let quiet = last?.quiet ?? 0;
      for (let i = 0; i < samples.length; i += 2) {
        const distance = next(time), gain = next(level), share = next(mix);
        for (let side = 0; side < 2; side++) {
          let wet = memory.read(distance, side);
          if (share < 1) wet = share * wet + (1 - share) * memory.read(from, side);
          samples[i + side] = settle(dry[i + side] + gain * wet);
        }
        memory.write(samples[i], samples[i + 1]);
        quiet = samples[i] || samples[i + 1] ? 0 : quiet + 1;
      }
      const done = input.ended && !mix.left && !time.left && quiet > goal + 2;
      this.echoes[index] = done ? undefined : { ...input.source, ...memory.save(), time, level, from, mix, quiet };
      return { sound: { ...input.sound, samples } };
    });
  }

  display({ sound, delay, feedback }: Row) {
    return plate(scope(delay, feedback, sound !== null), field("delay"), field("feedback"));
  }
}
