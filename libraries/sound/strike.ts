import { boolean, delta, gp, input, node, optional, output, setting, sound, typeOf, type Vector2 } from "@gemma/core";
import { glide, next, ramp, stereo, type Ramp } from "@gemma/core/blocks.ts";
import { period, soundSpan } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

const width = 236, height = 112, rim = 10, middle = width / 2, window = 1.5, pace = (width - 2 * rim) / window;
type Point = readonly [at: number, level: number, down: boolean];
interface Gate { time: number; rise: number; gain: Ramp; pending: boolean; pulse: boolean; points: Point[] }
interface Known { start?: boolean | null; startPressed?: boolean; gate?: Gate }

function strip(gate: Gate | null, connected: boolean) {
  const top = 32, bottom = height - 13, right = width - rim;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!connected) return void p.show(null, 0, 0, width, height);
    for (const y of [top, bottom]) p.path([[rim, y], [right, y]], { stroke: "faint" });
    const line: Vector2[] = [[rim, bottom]];
    if (gate) {
      const x = (at: number) => right - (gate.time - at) * pace;
      const y = (level: number) => bottom - level * (bottom - top);
      gate.points.forEach(([at, level, down], i) => {
        const left = x(at), end = x(gate.points[i + 1]?.[0] ?? gate.time);
        if (left < rim) line[0] = [rim, y(level)];
        else line.push([left, y(level)]);
        if (!down) return;
        if (end > rim) p.rect(Math.max(left, rim), 13, end - Math.max(left, rim), 6, { fill: "hand", radius: 1 });
        if (left >= rim && !gate.points[i - 1]?.[2]) p.path([[left, 10], [left, 22]], { stroke: "hand", width: 2 });
      });
    }
    const end: Vector2 = [right, bottom - (gate?.gain.value ?? 0) * (bottom - top)];
    line.push(end);
    p.path(gp.trail([...line, [right, bottom], [rim, bottom]], true), "#78edcb20");
    p.path(line, { stroke: "cable", width: 1.6, glow: 3 });
    p.circle(...end, 3, "cable");
  }).ports({ input: "sound", output: "sound" });
}

function pad(down: boolean, struck: number | null) {
  const light = down ? 1 : struck === null ? 0 : Math.max(0, 1 - struck / 0.3) ** 2;
  return canvas(width, 84, p => {
    const ink = gp.blend("#14191b", "#ffb45e", light), y = down ? 44 : 41;
    p.rect(0, 0, width, 84, "hole");
    p.rect(3, down ? 5 : 2, width - 6, 76, { radius: 4, fill: ["#4b5357", "#2b3235"], stroke: ink, width: 2, lift: down ? 1 : 4 });
    for (const r of [27, 19.5]) {
      p.circle(middle, y + 1, r, { stroke: "#ffffff1c", width: 2 });
      p.circle(middle, y, r, { stroke: ink, width: 2 });
    }
    p.circle(middle, y, 12, { fill: ink, glow: 9 * light });
  }).cursor("pointer").onDrag({ startPressed: ({ held }) => held }).ports({ input: "start" });
}

export default node({
  name: "Strike", accent: "#f0a35e",
  description: "Let a sound through while Start or the pad is down",
  tags: ["audio", "hit", "trigger", "play", "drum", "kick", "snare", "hi-hat", "clap", "percussion", "pad", "note", "gate", "retrigger", "envelope", "start"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9.6q7-3.4 14 0v4q-7 3.4-14 0zM2 9.6q7 3.4 14 0M8.6 9L13.4 2"/><circle cx="13.6" cy="1.9" r=".9" fill="currentColor"/>
  </svg>`,
  settings: { startPressed: setting(boolean(), false) },
  inputs: {
    sound: input(sound(), null, "The sound to let through."),
    start: input(optional(boolean()), null, "Open the gate while this is on."),
  },
  outputs: { sound: output(sound(), "The sound with a short attack and release.") },
  execute({ sound, start, startPressed }, { start: before, startPressed: pressed, gate }: Known) {
    if (!typeOf("sound") && !sound) return { sound: null, gate: null };
    delta();
    const held = start === true || startPressed, rising = start === true && !before || startPressed && !pressed;
    const time = gate?.time ?? 0, rate = sound?.rate ?? 48000, samples = stereo((sound?.samples.length ?? 0) / 2);
    const at = gate?.pending ? 0 : glide(rate, period(), samples.length / 2, soundSpan(rate).live).wait;
    const points = gate?.points.slice() ?? [], rise = rising || !gate && held ? time + at / rate : gate?.rise ?? -window;
    let pending = rising || !gate && held || !!gate?.pending, pulse = !!gate?.pulse;
    let gain = { ...gate?.gain ?? ramp(undefined, 0, 0) };
    function aim(down: boolean, at: number) {
      points.push([at, gain.value, down]);
      gain = ramp(gain, down ? 1 : 0, Math.round(rate * (down ? 0.005 : 0.025)));
    }
    if (!samples.length && !held && !pulse && gain.goal) aim(false, time);
    for (let i = 0; sound && i < samples.length; i += 2) {
      if (i === 2 * at) {
        if (pending) {
          pulse = !held;
          pending = false;
          aim(true, time + at / rate);
        } else if (!held && !pulse && gain.goal) aim(false, time + at / rate);
      }
      const ending = gain.left === 1, level = next(gain);
      samples[i] = sound.samples[i] * level;
      samples[i + 1] = sound.samples[i + 1] * level;
      if (ending || pulse && !gain.left) {
        const at = time + (i / 2 + 1) / rate;
        if (pulse) aim(false, at);
        else points.push([at, level, !!gain.goal]);
        pulse = false;
      }
    }
    const end = time + samples.length / (2 * rate);
    while (points.length > 1 && points[1][0] <= end - window) points.shift();
    return { sound: sound && { ...sound, samples }, gate: { time: end, rise, gain, pending, pulse, points } };
  },
  display: ({ start, startPressed }, { gate = null }) =>
    plate(strip(gate, !!typeOf("sound")), pad(startPressed || start === true, gate && gate.time - gate.rise)),
});
