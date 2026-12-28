import { array, boolean, dense, input, node, number, optional, output, setting, string, struct, typeOf, type Sets } from "@gemma/core";
import { clamp, timeline, wrapped } from "@gemma/core/internal.ts";
import { canvas, field, plate, roundUp, row } from "@gemma/ui";

const width = 542, left = 103, span = width - left - 21, top = 48, pitch = 48;
const whole = number({ min: 0, step: 1 });
const bar = struct({ name: string(), from: whole, to: whole }, "bar");
const initial = [{ name: "Lift", from: 0, to: 24 }, { name: "Fall", from: 18, to: 48 }, { name: "Land", from: 48, to: 64 }];
const port = (i: number) => "bar" + i;
const title = (name: string, i: number) => name.trim() || "Bar " + (i + 1);
const defaultFrames = 96, lengthOf = (frames: number) => Math.max(2, Math.round(frames));
const within = (last: number) => ({ name, from, to }: { name: string; from: number; to: number }) =>
  ({ name, from: Math.min(from, last - 1), to: Math.min(to, last) });

function fraction(rate: number) {
  const nominal = rate === 23.976 ? 24 : rate === 29.97 ? 30 : rate === 59.94 ? 60 : 0;
  return nominal ? [nominal * 1000, 1001] : [rate, 1];
}

function moment(time: number | undefined, rate: number, stop: number) {
  const [numerator, denominator] = fraction(rate);
  return time === undefined ? timeline(numerator, denominator, stop) : Math.floor(time * numerator / denominator + 1e-8);
}

export default node({
  name: "Timeline", accent: "#ffbc73",
  description: "Drag bars on a frame ruler to time movements together",
  tags: ["timing", "sequence", "overlap", "frames", "playhead", "scrub", "layers", "schedule", "progress", "animation", "step", "loop"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linecap="round"><path stroke-width="3" d="M2 4h5M6 9h7M11 14h5"/><path stroke-width="1.4" d="M9 1v16"/></svg>`,
  settings: {
    bars: setting(array(bar), initial, "", { check(bars) {
      if (!bars.length) throw "A timeline needs a bar";
      for (const { from, to } of bars) if (!Number.isInteger(from) || !Number.isInteger(to) || from >= to) throw "A bar ends at least one frame after it starts";
    } }),
    parked: setting(number({ min: -1, step: 1 }), -1),
    loop: setting(boolean(), true),
  },
  inputs: {
    time: input(optional(number()), null, "Where to read, in seconds, instead of running by itself."),
    frames: input(number({ min: 2, step: 1 }), defaultFrames, "The length in frames."),
    rate: input(number({ min: 1, unit: "fps" }), 24, "The number of frames in a second."),
  },
  outputs: ({ bars }) => ({
    frame: output(number(), "The frame at the playhead, starting at zero."),
    ...Object.fromEntries(dense(bars).map(({ name }, i) => [port(i), output(number(), "Progress from 0 at the start of this bar to 1 at its end.", { label: title(name, i) })])),
  }),
  execute({ bars, frames, rate, time, parked, loop }) {
    if (frames === null || rate === null || time === null) return null;
    const count = lengthOf(frames), last = count - 1;
    const at = parked >= 0 ? Math.round(parked) : moment(time, rate, loop ? Infinity : last);
    const frame = loop && parked < 0 ? wrapped(at, count) : clamp(at, 0, last);
    const progress = dense(bars).map(within(last)).map(({ from, to }, i) => [port(i), clamp((frame - from) / (to - from))]);
    return { frame, ...Object.fromEntries(progress) };
  },
  display({ bars, frames, rate, parked, loop }, { frame = null }) {
    const source = dense(bars), count = lengthOf(frames ?? source.reduce((n, bar) => Math.max(n, bar.to + 1), defaultFrames));
    const last = count - 1, list = source.map(within(last));
    const unit = count / span, x = (at: number) => left + at / unit;
    const height = top + pitch * list.length + 6;
    const paused = parked >= 0, current = paused ? Math.min(last, parked) : Math.floor(frame ?? 0), seek = (at: number) => clamp(Math.round(at), 0, last);
    const scale = canvas(width, height, p => {
      p.rect(0, 0, width, height, "paper");
      p.rect(5, 5, left - 16, top - 12, "glass");
      p.show(frame === null ? null : current, 10, 5, left - 26, top - 12, { color: paused ? "hand" : "cable", size: 19 });
      const [numerator, denominator] = fraction(rate ?? 24), second = numerator / denominator;
      const step = Math.round(Math.max(1, Math.ceil(48 * unit / second)) * second);
      const small = Math.max(1, Math.round(roundUp(unit * 6)));
      for (let f = 0; f <= count; f += small) p.path(`M${x(f)} ${top - 6}v5`, { stroke: "#59716a" });
      for (let f = 0; f <= count; f += step) {
        p.show(Number((f * denominator / numerator).toFixed(3)) + "s", x(f), 11, undefined, undefined, { color: "#64776e", size: 11 });
        p.show(String(f), x(f), 29, undefined, undefined, { color: "#24423c", size: 13 });
        p.path(`M${x(f)} ${top - 9}V${height - 6}`, { stroke: "#53716766" });
      }
      p.path(`M${left - 5} ${top}H${width - 9}`, { stroke: "#59716a" });
      list.forEach(({ name, from, to }, i) => {
        const y = top + pitch * i + 11, a = x(from), b = x(to), w = b - a;
        p.show(name, 7, y - 3, left - 24, 32, { type: `bars.${i}.name`, size: 14, align: "start" });
        const stops = list.flatMap((bar, j) => i === j ? [] : [bar.from, bar.to]);
        const drag = (part: "from" | "to" | "bar"): Sets => ({
          bars: ({ dx, shift }) => {
            const distance = dx * unit, edges = part === "bar" ? [from, to] : [part === "from" ? from : to];
            let by = Math.round(distance), near = Math.min(0.75, unit * 4);
            if (!shift) for (const edge of edges) for (const stop of stops) {
              const gap = Math.abs(stop - edge - distance);
              if (gap < near) near = gap, by = stop - edge;
            }
            const original = source[i];
            if (part !== "bar") {
              const at = part === "from" ? clamp(from + by, 0, to - 1) : clamp(to + by, from + 1, last);
              return at === list[i][part] ? source : source.with(i, { ...original, [part]: at });
            }
            by = clamp(by, -from, last - to);
            if (!by) return source;
            const start = from + by;
            return source.with(i, { name, from: start, to: start + original.to - original.from });
          },
        });
        const radius = Math.min(4, w / 2), lit = clamp(((frame ?? 0) - from) / (to - from));
        p.rect(a, y, w, 26, { fill: ["#b4d3c7", "#90b6aa"], radius });
        if (lit) p.rect(a, y, w * lit, 26, { fill: ["#59b49d", "#349780"], radius: Math.min(radius, w * lit / 2) });
        p.rect(a, y, w, 26, { radius, stroke: "#295449" });
        if (w < 64) {
          const after = a < left + span / 2;
          const start = after ? b + 9 : a - 119;
          p.show(from + " – " + to, start, y, 110, 26, { size: 12, color: "#24423c", align: after ? "start" : "end", cursor: "grab", onDrag: drag("bar") });
        } else {
          p.show(String(from), a + 8, y, w / 2 - 9, 26, { size: 12, align: "start", color: "#123930" });
          p.show(String(to), a + w / 2, y, w / 2 - 8, 26, { size: 12, align: "end", color: "#123930" });
        }
        const inner = Math.min(w / 4, 9);
        p.rect(a + inner, y - 3, w - inner * 2, 32, { cursor: "grab", onDrag: drag("bar") });
        for (const [edge, at] of [["from", a], ["to", b]] as const) {
          if (w >= 15) p.path(`M${at + (edge === "from" ? 4 : -4)} ${y + 7}v12`, { stroke: "#265245", width: 1.5 });
          p.rect(at - (edge === "from" ? 8 : inner), y - 4, inner + 8, 34, { cursor: "ew-resize", onDrag: drag(edge) });
        }
      });
      if (frame !== null) {
        const head = x(frame);
        p.path(`M${head} 39V${height - 4}`, { stroke: "#bd432f", width: 1.8 });
        p.path(`M${head - 6} 34h12v8l-6 6-6-6Z`, { fill: "#cc482e", stroke: "#733425" });
      }
      p.rect(left - 10, 0, span + 20, top, { cursor: "ew-resize", onDrag: { parked: ({ from, dx }) => seek((from.x + dx - left) * unit) } });
    }).ports({ input: "time", output: "frame", at: 22 / height });
    list.forEach((_, i) => scale.ports({ output: port(i), at: (top + pitch * (i + 0.5)) / height }));
    const keys = canvas(width, 36, p => {
      const step = (by: number) => ({ parked: loop ? wrapped(current + by, count) : seek(current + by) });
      const add = Math.min(last, Math.max(1, Math.round(rate ?? 24))), start = Math.min(last - add, list.at(-1)?.to ?? 0);
      p.show("−1", 0, 0, 54, 36, { fill: "key", onPress: step(-1) });
      p.show(paused ? typeOf("time") ? "Follow" : "Play" : "Pause", 60, 0, 83, 36, { fill: "key", onPress: { parked: paused ? -1 : current } });
      p.show("+1", 149, 0, 54, 36, { fill: "key", onPress: step(1) });
      p.show(loop ? "Loop" : "Once", 213, 0, 75, 36, { fill: "key", onPress: { loop: !loop } });
      p.show("Add bar", 303, 0, 103, 36, { fill: "key", onPress: { bars: [...source, { name: title("", source.length), from: start, to: start + add }] } });
      p.show("Remove last", 412, 0, 130, 36, { fill: "key", onPress: source.length > 1 && { bars: source.slice(0, -1) } });
    });
    return plate(scale, keys, row(field("frames"), field("rate")));
  },
});
