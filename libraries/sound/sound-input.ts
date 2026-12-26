import { createSound, gp, instruments, node, output, sound, ui, type Tools, setting, string } from "@gemma/core";
import { measure, meter, width } from "./meter.ts";

const height = 124, middle = height / 2;

function microphone(p: Tools, push: number) {
  const { draw } = p, { linear, blend } = gp, x = 60, head = { w: 46, h: 72, y: 6 }, left = x - head.w / 2, lit = blend("#5d686c", instruments.mint, push);
  const bow = `M${x - 34} 46V50A34 34 0 0 0 ${x + 34} 50V46`, steel = linear("#fbfcf9", "#7c888c");
  draw.path(bow, { stroke: "#20272a", strokeWidth: 8, round: true });
  draw.path(bow, { stroke: "#aab3b5", strokeWidth: 5.6, round: true });
  draw.rect(x - 4, 84, 8, 28, { fill: "#20272a" });
  draw.rect(x - 2.8, 84, 5.6, 28, { fill: linear("#fbfcf9", "#7c888c", 90) });
  draw.rect(x - 27, 109, 54, 11, { radius: 5, fill: "#20272a", shadow: p.cast(2) });
  draw.rect(x - 26, 110, 52, 9, { radius: 4.4, fill: steel });
  draw.rect(left - 1, head.y - 1, head.w + 2, head.h + 2, { radius: 24, fill: "#20272a", shadow: p.cast(2) });
  draw.rect(left, head.y, head.w, head.h, { radius: 23, fill: steel });
  draw.rect(left + 4, head.y + 4, head.w - 8, head.h - 8, { radius: 19, fill: "#0c1012" });
  let slits = "";
  for (let y = head.y + 11; y < head.y + head.h - 8; y += 6.4) {
    const cap = Math.max(0, head.y + 23 - y, y - (head.y + head.h - 23)), half = Math.sqrt(Math.max(0, 19 ** 2 - cap ** 2)) - 4;
    if (half > 0) slits += `M${x - half} ${y}h${2 * half}`;
  }
  draw.path(slits, { stroke: lit, strokeWidth: 3, round: true });
}

export default node({
  name: "Sound Input", accent: "#f0a35e",
  description: "Sound from a microphone or another input, live",
  tags: ["microphone", "audio", "mic", "record", "line in", "live", "voice", "speech", "instrument", "device", "capture", "listen", "monitor"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="6.4" y="1.8" width="5.2" height="8.6" rx="2.6"/><path d="M3.6 8.4a5.4 5.4 0 0 0 10.8 0M9 13.8v2.6M6.4 16.4h5.2"/>
  </svg>`,
  types: {} as { report: readonly number[] },
  settings: { device: setting(string(), "") },
  outputs: { sound: output(sound(), "The live sound of the input.") },
  execute({ config: { device }, listen, report }) {
    const heard = createSound("input", { device });
    report(measure(listen(heard)));
    return { sound: heard };
  },
  display({ report, config: { device } }) {
    const levels = report ?? [0, 0, 0, 0, 0];
    const panel = instruments.face(width, height, p => {
      microphone(p, levels[4]);
      meter(p, height, levels);
    });
    return [
      ui.ports(ui.fixed(width, height, panel), { output: "sound", at: middle / height }),
      instruments.springKeys([[ui.device("device", "microphone"), device || "System default"]], { width }),
    ];
  },
});
