import { type Vector2, all, type Sound, type Step, type Decibels, type Seconds } from "@gemma/core";
import { convert, cut, latency, next, ramp, standard, stereo, type Conversion, type Ramp } from "@gemma/core/blocks.ts";
import { controlDrag, soundSpan } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, type Look } from "@gemma/ui";
import { settle } from "./samples.ts";

const { abs, exp, log, max, min, round } = Math;
const width = 296, height = 132, center = width / 2, top = 15, range = height - 45, reach = center - 32;
const deepest = 48, slowest = 5, base = 0.001, scale = log(1 + slowest / base);
const fraction = (time: number) => log(1 + time / base) / scale;
const rateOf = (time: number, rate: number) => time ? exp(log(0.01) / (time * rate)) : 0;

function curve(depth: number | null, attack: number | null, release: number | null, reduction: number | null) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (depth === null || attack === null || release === null) return void p.show(null, 0, 0, width, height);
    const y = top + range * depth / deepest;
    const grip = { cursor: "ns-resize", onDrag: controlDrag("depth", ({ dy }) => ({ depth: moved(depth, dy, deepest / range, { min: 0, max: deepest }) })) } satisfies Look;
    p.rect(0, 0, width, height, grip);
    for (let i = 0; i <= 4; i++) {
      const line = top + range * i / 4;
      p.path([[10, line], [width - 10, line]], { stroke: "faint", opacity: i ? 0.45 : 1 });
    }
    const span = 16, part = (time: number) => reach * fraction(time);
    const low = center - span, high = center + span, a = low - part(attack), b = high + part(release);
    const drop: Vector2[] = [[10, top], [a, top]], rise: Vector2[] = [[high, y]];
    for (let i = 1; i <= 40; i++) {
      const t = i / 40, h = (y - top) * 0.01 ** t;
      drop.push([a + t * part(attack), y - h]);
      rise.push([high + t * part(release), top + h]);
    }
    p.path([...drop, [low, y], ...rise, [b, top], [width - 10, top]], { stroke: "hand", width: 2, glow: 2 });
    if (reduction) {
      const at = top + range * min(reduction, deepest) / deepest;
      p.path([[10, at], [width - 10, at]], { stroke: "cable", width: 2 });
      p.show(-round(10 * reduction) / 10, center, height - 14, undefined, undefined, { unit: "dB", color: "cable", size: 11 });
    }
    p.circle(center, y, 8, { fill: "handle", color: "hand", ...grip });
    function knob(key: string, time: number, x: number, sign: number) {
      const slide = { cursor: "ew-resize", onDrag: controlDrag(key, ({ dx }) => ({ [key]: dx ? Number((base * Math.expm1(scale * moved(fraction(time), dx * sign, 1 / reach, { min: 0, max: 1 }))).toPrecision(4)) : time })) } satisfies Look;
      p.rect(x - 13, 2, 26, 31, slide);
      p.circle(x, top, 7, { fill: "handle", color: "hand", ...slide });
      p.show(time, sign < 0 ? min(x, center - 86) : max(x, center + 86), height - 14, undefined, undefined, { unit: "s", size: 11, color: "quiet", align: sign < 0 ? "start" : "end" });
    }
    knob("attack", attack, a, -1);
    knob("release", release, b, 1);
  }).ports({ input: "sound", output: "sound", at: 0.26 }).ports({ input: "key", output: "reduction", at: 0.74 });
}

interface Shift { delay: number; elapsed: number; audio?: Conversion }
interface Follower {
  depth: Ramp;
  envelope: number;
  rate: number;
  waiting: number;
  audio?: Conversion;
  control?: Conversion;
  shift?: Shift;
}

type Row = {
  /** The sound to turn down. */
  sound: Sound | null;
  /** The louder channel controls both sides, reaching full depth at full scale. */
  key: Sound | null;
  /** How far to turn down the sound. */
  depth: Decibels<0, 48> & Step<0.1> | null;
  /** Seconds to reach 99% of the reduction, with zero for an immediate dip. */
  attack: Seconds<0, 5> & Step<0.001> | null;
  /** Seconds to recover 99% after the key stops. */
  release: Seconds<0, 5> & Step<0.001> | null;
};

type Result = {
  /** The sound with both channels turned down together. */
  sound: Sound | null;
  /** Decibels removed at the last sample. */
  reduction: Decibels | null;
};

export default class Duck {
  static meta = {
    name: "Duck", accent: "#f0a35e",
    description: "Turn one sound down while another plays, then bring it back up",
    tags: ["audio", "ducking", "sidechain", "side chain", "key", "voiceover", "compressor", "gain", "reduction", "envelope", "dynamics"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
      <path d="M1.5 4h2c2 0 1 10 4 10h1c1 0 1-10 8-10"/>
    </svg>`,
  };
  private followers: (Follower | undefined)[] = [];
  depth: Decibels<0, 48> & Step<0.1> = 12;
  attack: Seconds<0, 5> & Step<0.001> = 0.005;
  release: Seconds<0, 5> & Step<0.001> = 0.45;

  execute(given: readonly Row[]): Result[] {
    this.followers.length = given.length;
    return given.map(({ sound, key, depth, attack, release }, index) => {
      const follower = this.followers[index];
      if (depth === null || attack === null || release === null) {
        this.followers[index] = undefined;
        return { sound: null, reduction: null };
      }
      const rate = sound?.rate ?? follower?.rate ?? key?.rate ?? standard;
      const clock = soundSpan(rate), last = follower?.rate === rate ? follower : undefined;
      const keyRate = key?.rate ?? last?.control?.source ?? rate, delay = latency(keyRate, rate);
      const programme = sound ?? { rate, samples: stereo(clock.count) };
      const trigger = key ?? { rate: keyRate, samples: stereo(soundSpan(keyRate).count) };
      const due = clock.count + (last?.waiting ?? 0);
      const count = min(cut(programme, rate, last?.audio, due, delay), cut(trigger, rate, last?.control, due, delay));
      const waiting = due - count;
      const audio = convert(programme, rate, last?.audio, count, delay, waiting);
      const control = convert(trigger, rate, last?.control, count, delay, waiting);
      const dry = audio.sound.samples, side = control.sound.samples, samples = stereo(count);
      const down = rateOf(attack, rate), up = rateOf(release, rate);
      const frames = max(1, round(rate * 0.005)), amount = ramp(follower?.depth, depth, frames);
      const oldDelay = last?.audio?.delay ?? 0;
      const shift = last && oldDelay !== delay ? { delay: oldDelay, elapsed: 0, audio: last.audio } : last?.shift;
      const prior = shift && convert(programme, rate, shift.audio, count, shift.delay, waiting);
      const earlier = prior?.sound.samples, start = shift ? max(0, delay - shift.delay) : 0;
      let envelope = follower?.envelope ?? 0;
      for (let i = 0; i < samples.length; i += 2) {
        const level = min(1, max(abs(side[i]), abs(side[i + 1])));
        envelope = level + (envelope - level) * (level > envelope ? down : up);
        const gain = 10 ** (-next(amount) * envelope / 20);
        const fade = shift ? min(1, max(0, (shift.elapsed + i / 2 - start + 1) / frames)) : 1;
        samples[i] = gain * (earlier ? earlier[i] * (1 - fade) + dry[i] * fade : dry[i]);
        samples[i + 1] = gain * (earlier ? earlier[i + 1] * (1 - fade) + dry[i + 1] * fade : dry[i + 1]);
      }
      const state: Follower = { rate, depth: amount, envelope: settle(envelope), waiting };
      if (audio.state) state.audio = audio.state;
      if (control.state) state.control = control.state;
      if (shift && shift.elapsed + count < start + frames) {
        state.shift = { delay: shift.delay, elapsed: shift.elapsed + count };
        if (prior?.state) state.shift.audio = prior.state;
      }
      this.followers[index] = state;
      return { sound: { ...audio.sound, samples }, reduction: amount.value * state.envelope };
    });
  }

  display({ depth, attack, release }: Row) {
    const { outputs, index } = all<Duck>(), reduction = outputs[index]?.reduction;
    return plate(
      curve(depth, attack, release, reduction ?? null), field("depth"), field("attack"), field("release"),
    );
  }
}
