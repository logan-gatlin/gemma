import { type Sound, type Range, type Unit, type Seconds } from "@gemma/core";
import { glide, next, ramp, stereo, type Ramp } from "@gemma/core/blocks.ts";
import { incoming, settle, type Source } from "./samples.ts";
import { canvas, field, moved, plate, row, steady, type Look } from "@gemma/ui";
import { controlDrag, period, soundSpan, clamp, plugged } from "@gemma/core/internal.ts";
import { rough, seconds, viewOf } from "./timeline.ts";

const height = 118, plan = { width: 124, middle: height / 2, least: 22, most: 98 }, fade = { width: 164, rim: 13, top: 13, foot: height - 24 };
const smallest = 1, largest = 80, briefest = 0.05, longest = 60, speed = 343, shades = 10;
const span = fade.width - 2 * fade.rim, tall = fade.foot - fade.top;
const { log, max, min } = Math;
const part = (size: number) => log(size / smallest) / log(largest / smallest);
const sizeAt = (t: number) => smallest * (largest / smallest) ** clamp(t);

const source = [0.24, 0.7];

function rays(size: number, decay: number, side: number, left: number, top: number) {
  const paths = Array<string>(shades).fill(""), reach = speed * decay / (3 * size);
  let [x, y, vx, vy, gone] = [...source, 0.83, 0.557, 0];
  for (let i = 0; i < 90 && gone < reach; i++) {
    const t = min(vx > 0 ? (1 - x) / vx : -x / vx, vy > 0 ? (1 - y) / vy : -y / vy), shade = Math.floor(shades * gone / reach);
    const [nx, ny] = [x + vx * t, y + vy * t];
    paths[shade] += `M${(left + x * side).toFixed(1)} ${(top + y * side).toFixed(1)}L${(left + nx * side).toFixed(1)} ${(top + ny * side).toFixed(1)}`;
    if (nx < 1e-6 || nx > 1 - 1e-6) vx = -vx;
    if (ny < 1e-6 || ny > 1 - 1e-6) vy = -vy;
    [x, y, gone] = [nx, ny, gone + t];
  }
  return paths;
}

function hall(size: number | null, decay: number | null, sounding: boolean) {
  const color = sounding ? "cable" : "quiet", range = plan.most - plan.least;
  return canvas(plan.width, height, p => {
    const from = part(size ?? smallest), grip = { cursor: "ew-resize", onDrag: controlDrag("size", ({ dx }) => ({ size: dx ? Number(sizeAt(moved(from, dx, 2 / range)).toPrecision(4)) : size })) } satisfies Look;
    p.rect(0, 0, plan.width, height, { fill: "glass", ...grip });
    if (size === null) return void p.show(null, 0, 0, plan.width, height);
    const side = plan.least + range * from, x = (plan.width - side) / 2, y = plan.middle - side / 2;
    p.rect(x, y, side, side, { stroke: "quiet", width: 1.6 });
    if (decay !== null) rays(size, decay, side, x, y).forEach((d, i) => {
      if (d) p.path(d, { stroke: color, opacity: 0.9 * (1 - i / shades) ** 2, width: 1.1 });
    });
    p.circle(x + source[0] * side, y + source[1] * side, 2.6, color);
    p.rect(x + side - 4, y, 8, side, { radius: 3, fill: "handle", color: "hand", ...grip });
  });
}

function tail(decay: number | null, sounding: boolean) {
  const { width, rim, top, foot } = fade, view = steady(viewOf(decay ?? 0, 4));
  const grip = { cursor: "ew-resize", onDrag: controlDrag("decay", ({ dx }) => ({ decay: decay === null ? undefined : moved(decay, dx, view / span, { min: briefest, max: min(longest, view) }) })) } satisfies Look;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, { fill: "glass", ...grip });
    seconds(p, rim, foot, span, view);
    if (decay === null) return;
    const end = span * decay / view;
    let bars = `M${rim} ${foot - 1}V${top}`;
    for (let i = 1; 3 * i < end; i++) bars += `M${rim + 3 * i} ${foot - 1}v${(-max(1, tall * (1 - 3 * i / end) * (0.45 + 0.55 * rough(i)))).toFixed(1)}`;
    p.path(bars, { stroke: sounding ? "cable" : "quiet", width: 1.7 });
    p.path([[rim, top], [rim + end, foot]], { stroke: plugged("decay") ? "cable" : "hand", width: 1.2 });
    p.circle(rim + end, foot - 2, 7, { fill: "handle", color: "hand", ...grip });
  });
}

const lines = 16, page = 256;
const pages = (count: number) => Array.from({ length: count }, () => new Float32Array(page * lines));
const lengths = (size: number, rate: number) => Float64Array.from({ length: lines }, (_, i) => max(lines, Math.round(size * 3.4 ** (i / 15) * rate / (3 * speed))));
const between = (a: number, b: number, amount: number) => a + (b - a) * amount;

function walls(from: Float64Array, to: Float64Array, amount: number, lasting: number) {
  const gains = new Float64Array(lines), poles = new Float64Array(lines);
  let kept = 0;
  for (let i = 0; i < lines; i++) {
    const low = 10 ** (-3 * between(from[i], to[i], amount) / lasting), high = low ** (1 / 0.3);
    const pole = (low - high) / (low + high), gain = low * (1 - pole);
    gains[i] = gain;
    poles[i] = pole;
    if (pole < 1) kept += gain * gain / (1 - pole * pole) / lines;
  }
  return { gains, poles, level: 0.125 * Math.sqrt(max(0, 1 - kept)) };
}

function scatter(heard: Float32Array) {
  for (let half = lines / 2; half >= 1; half /= 2) {
    for (let start = 0; start < lines; start += 2 * half) {
      for (let i = start; i < start + half; i++) {
        const a = heard[i], b = heard[i + half];
        heard[i] = a + b;
        heard[i + half] = a - b;
      }
    }
  }
}

interface Hall extends Source {
  size: Ramp;
  decay: Ramp;
  from: Float64Array;
  to: Float64Array;
  goals: Float64Array;
  start: number;
  end: number;
  before: ReturnType<typeof walls>;
  after: ReturnType<typeof walls>;
  held: Float32Array;
  lap: number;
  history: Float32Array[];
  at: number;
  phase: number;
  quiet: number;
}

function room(rate: number, size: number, decay: number, count: number, last?: Hall) {
  const { frames, wait } = glide(rate, period(), count, soundSpan(rate).live), from = last?.from ?? lengths(size, rate);
  const first = last?.phase ? lines - last.phase : 0;
  const delay = Math.ceil(Math.max(0, wait - first) / lines) * lines;
  const after = last?.after ?? walls(from, from, 1, decay * rate);
  return {
    rate, size: ramp(last?.size, size, frames, delay), decay: ramp(last?.decay, decay, frames, delay),
    from, to: last?.to ?? from, goals: last?.goals ?? from, start: last?.start ?? 1, end: last?.end ?? 1,
    before: last?.before ?? after, after, held: last?.held ?? new Float32Array(lines),
    lap: last?.lap ?? from[lines - 1], history: last?.history ?? pages(Math.ceil(from[lines - 1] / page)),
    at: last?.at ?? 0, phase: last?.phase ?? 0, quiet: last?.quiet ?? 0,
  };
}

function turn(hall: Hall, rate: number) {
  const moving = hall.size.left, fading = hall.decay.left;
  if (moving || fading) {
    for (let i = 0; i < lines; i++) {
      next(hall.size);
      next(hall.decay);
    }
    if (moving) hall.goals = lengths(hall.size.value, rate);
  }
  if (hall.end === 1) {
    hall.from = hall.to;
    if (hall.goals.some((delay, i) => delay !== hall.from[i])) {
      hall.to = hall.goals;
      hall.end = 0;
      const { history, at, lap } = hall, size = hall.to[lines - 1];
      if (size > lap) {
        hall.history = pages(Math.ceil(size / page));
        for (let age = 1; age <= lap; age++) {
          const a = at < age ? at + lap - age : at - age, b = size - age;
          const read = history[Math.floor(a / page)], write = hall.history[Math.floor(b / page)];
          for (let i = 0; i < lines; i++) write[b % page * lines + i] = read[a % page * lines + i];
        }
        hall.lap = size;
        hall.at = 0;
      }
    }
  }
  hall.before = hall.after;
  hall.start = hall.end;
  if (fading || hall.start < 1) {
    hall.end = min(1, hall.start + lines / (rate * 0.06));
    hall.after = walls(hall.from, hall.to, hall.end, hall.decay.value * rate);
  }
}

function reflect(hall: Hall, rate: number, dry: Float32Array) {
  const samples = stereo(dry.length / 2), heard = new Float32Array(lines);
  for (let j = 0; j < dry.length; j += 2) {
    if (!hall.phase) turn(hall, rate);
    const { history, held, from, to, before, after, at, lap } = hall;
    const t = (hall.phase + 1) / lines, u = between(hall.start, hall.end, t), mix = u * u * (3 - 2 * u);
    let left = 0, right = 0, silent = !dry[j] && !dry[j + 1];
    for (let i = 0; i < lines; i++) {
      const a = (at < from[i] ? at + lap : at) - from[i];
      let tap = history[Math.floor(a / page)][a % page * lines + i];
      if (hall.start < 1) {
        const b = (at < to[i] ? at + lap : at) - to[i];
        tap = between(tap, history[Math.floor(b / page)][b % page * lines + i], mix);
      }
      const gain = between(before.gains[i], after.gains[i], t), pole = between(before.poles[i], after.poles[i], t);
      heard[i] = held[i] = settle(gain * tap + pole * held[i]);
      if (heard[i]) silent = false;
      left += i & 2 ? -heard[i] : heard[i];
      right += i & 4 ? -heard[i] : heard[i];
    }
    samples[j] = left;
    samples[j + 1] = right;
    scatter(heard);
    const level = between(before.level, after.level, t);
    const index = Math.floor(at / page), offset = at % page * lines;
    for (let i = 0; i < lines; i++) history[index][offset + i] = 0.25 * heard[i] + (i & 8 ? -level : level) * dry[j + (i & 1)];
    hall.at = at + 1 === lap ? 0 : at + 1;
    hall.phase = (hall.phase + 1) % lines;
    hall.quiet = silent ? hall.quiet + 1 : 0;
  }
  return samples;
}

type Row = {
  /** The sound to put in the room. */
  sound: Sound | null;
  /** How large the room is, in meters. */
  size: Range<1, 80> & Unit<"m"> | null;
  /** How long the sound lingers, in seconds. */
  decay: Seconds<0.05, 60> | null;
};

type Result = {
  /** Only the reflections, ready to mix with the original sound. */
  wet: Sound | null;
};

export default class Room {
  static meta = {
    name: "Room", accent: "#f0a35e",
    description: "Only the reflections of a sound in a room, from a small chamber to a cathedral",
    tags: ["audio", "wet", "return", "reverb", "reverberation", "hall", "church", "cathedral", "chamber", "plate", "space", "ambience", "echo", "effect"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 2h14v14H2ZM5 12l5.5-10L16 9l-6 7L2 8"/>
    </svg>`,
  };
  private halls: (Hall | undefined)[] = [];
  size: Range<1, 80> & Unit<"m"> = 12;
  decay: Seconds<0.05, 60> = 1.5;

  execute(given: readonly Row[]): Result[] {
    this.halls.length = given.length;
    return given.map(({ sound, size, decay }, index) => {
      const hall = this.halls[index];
      const input = incoming(sound, hall);
      if (!input || size === null || decay === null) {
        this.halls[index] = undefined;
        return { wet: null };
      }
      const { rate, samples: dry } = input.sound;
      if (!sound && !hall) return { wet: input.sound };
      const state = room(rate, size, decay, dry.length / 2, hall?.rate === rate ? hall : undefined), samples = reflect(state, rate, dry);
      const done = input.ended && state.quiet >= state.lap;
      this.halls[index] = done ? undefined : { ...state, ...input.source };
      return { wet: { ...input.sound, samples } };
    });
  }

  display({ sound, size, decay }: Row) {
    return plate(
      row(hall(size, decay, sound !== null), tail(decay, sound !== null)).ports({ input: "sound", output: "wet" }),
      field("size", { step: 1 }), field("decay"),
    );
  }
}
