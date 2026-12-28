import { input, node, number, output, setting, sound, typeOf } from "@gemma/core";
import { measure, readings, soundKey, soundSpan, type Pass } from "@gemma/core/internal.ts";
import { standard } from "@gemma/core/blocks.ts";
import { canvas, plate } from "@gemma/ui";
import { incoming, type Source } from "./samples.ts";
import { lamps } from "./meter.ts";

const width = 270, height = 214, rows = [26, 78, 130, 182];
const shown = (n: number | null, ready: boolean) => n != null ? n.toFixed(1) : ready ? "−∞" : "—";
interface History {
  pass?: Pass | null;
  source?: Source | null;
  cable?: string | null;
  origin?: number;
  until?: number;
  reset?: number;
  gap?: boolean;
}

export default node({
  name: "Loudness", accent: "#f0a35e",
  description: "Measure a whole sound in LUFS, its loudest three seconds and when its true peak occurs",
  tags: ["audio", "loudness", "meter", "EBU", "R 128", "R128", "BS.1770", "integrated", "LUFS", "true peak", "dBTP", "level", "mastering"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
    <path d="M2 4h14M2 9h8m4 0h2M2 14h5m4 0h5"/>
  </svg>`,
  settings: { reset: setting(number(), 0) },
  inputs: { sound: input(sound(), null, "Measure from the start or last reset, counting silence and marking missing sound as a gap.") },
  outputs: {
    integrated: output(number({ unit: "LUFS" }), "Gated loudness over the whole pass, after 400 ms."),
    short: output(number({ unit: "LUFS" }), "The loudest complete three seconds.", { label: "3 s max" }),
    peak: output(number({ unit: "dBTP" }), "The highest true peak of either channel."),
    time: output(number({ unit: "s" }), "When the true peak occurred, in seconds from the start of the pass."),
  },
  execute({ sound, reset }, last: History) {
    if (!sound && !typeOf("sound")) return { ...readings(), pass: null, source: null, cable: null, steps: 0, gap: false };
    const cable = soundKey("sound"), same = last.cable === cable && last.reset === reset;
    const input = sound && incoming(sound, same ? last.source : undefined);
    const rate = input?.sound.rate ?? last.pass?.rate ?? standard, { first, count } = soundSpan(rate);
    const due = Math.round((last.until ?? 0) * rate);
    const resume = same && (!last.pass || last.pass.rate === rate) && first >= due;
    const origin = resume && last.origin != null ? last.origin : first / rate;
    const before = resume ? last.pass ?? undefined : undefined;
    const start = before && first === due && last.source ? before.end
      : Math.max(first - Math.round(origin * rate), before ? before.end + 1 : 0);
    const pass = input ? measure(input.sound, start, before) : before;
    const gap = !!pass?.gap || !!(resume && last.gap) || !input && count > 0;
    const source = input?.source ?? (resume && !count ? last.source : null);
    return { ...readings(pass), pass: pass ?? null, origin, until: (first + count) / rate, gap, source: source ?? null, cable, steps: pass?.steps ?? 0 };
  },
  display({ reset }, last) {
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      const meter = (i: number, value: number | null, ready: boolean) => {
        const y = rows[i], count = 22, scale = i === 2 ? 42 : 60;
        const lit = value == null ? 0 : Math.round(count * (1 + value / scale));
        lamps(p, count, k => k < lit, k => `M${15 + 5 * k} ${y - 7}v14`, 3.5);
        p.show(shown(value, ready), 126, y - 17, 77, 34, { align: "end", size: 22, color: "bright", font: "code" });
        p.show(i === 2 ? "dBTP" : "LUFS", 210, y - 12, 52, 24, { align: "start", size: 13, color: "quiet" });
      };
      meter(0, last.integrated ?? null, last.steps >= 4);
      meter(1, last.short ?? null, last.steps >= 30);
      meter(2, last.peak ?? null, last.steps > 0);
      p.show(`L ${shown(last.left, last.steps > 0)}    R ${shown(last.right, last.steps > 0)}`, 12, 139, 120, 20, { size: 11, align: "start", color: "quiet" });
      p.show("Reset", 12, 168, 60, 33, { fill: "key", onPress: { reset: reset + 1 } });
      if (last.gap) p.show("Gap", 75, 171, 42, 27, { size: 13, color: "hand" });
      p.show(last.time != null ? last.time.toFixed(3) + " s" : "—", 118, 162, 132, 40, { align: "end", size: 17, color: "cable", font: "code" });
    });
    ["integrated", "short", "peak", "time"].forEach((output, i) => face.ports({ output, at: rows[i] / height }));
    return plate(face.ports({ input: "sound" }));
  },
});
