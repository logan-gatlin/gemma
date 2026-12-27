import { address, delta, gp, node, output, read, setting, sound, type Sound } from "@gemma/core";
import { canvas, field, plate, type Pen } from "@gemma/ui";
import { measure, meter, peaks, width, type Peaks } from "./meter.ts";

const height = 124;

function microphone(p: Pen, push: number) {
  const x = 60, head = { w: 46, h: 72, y: 6 }, left = x - head.w / 2, lit = gp.blend("#5d686c", "#79e6bf", push);
  const bow = `M${x - 34} 46V50A34 34 0 0 0 ${x + 34} 50V46`;
  p.path(bow, { stroke: "#20272a", width: 8 });
  p.path(bow, { stroke: "#aab3b5", width: 5.6 });
  p.rect(x - 4, 84, 8, 28, { fill: ["#fbfcf9", "#7c888c", 90], stroke: "#20272a" });
  p.rect(x - 27, 109, 54, 11, { radius: 5, fill: "steel", lift: 2 });
  p.rect(left, head.y, head.w, head.h, { radius: 23, fill: "steel", lift: 2 });
  p.rect(left + 4, head.y + 4, head.w - 8, head.h - 8, { radius: 19, fill: "#0c1012" });
  let slits = "";
  for (let y = head.y + 11; y < head.y + head.h - 8; y += 6.4) {
    const cap = Math.max(0, head.y + 23 - y, y - (head.y + head.h - 23)), half = Math.sqrt(Math.max(0, 19 ** 2 - cap ** 2)) - 4;
    if (half > 0) slits += `M${x - half} ${y}h${2 * half}`;
  }
  p.path(slits, { stroke: lit, width: 3 });
}

export default node({
  name: "Sound Input", accent: "#f0a35e",
  description: "Sound from a microphone or another input, live",
  tags: ["microphone", "audio", "mic", "record", "line in", "live", "voice", "speech", "instrument", "device", "capture", "listen", "monitor"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="6.4" y="1.8" width="5.2" height="8.6" rx="2.6"/><path d="M3.6 8.4a5.4 5.4 0 0 0 10.8 0M9 13.8v2.6M6.4 16.4h5.2"/>
  </svg>`,
  settings: { device: setting(address("sound:"), "sound:") },
  outputs: { sound: output(sound(), "The live sound of the input.") },
  execute({ device }, { history }: { history?: Peaks }) {
    if (device) delta();
    const sound = device ? read<Sound>(device) : null;
    if (!sound) return { sound: null, history: null, levels: [0, 0, 0, 0, 0] };
    const heard = peaks(sound, history);
    return { sound, history: heard, levels: measure(heard) };
  },
  display: (_, { levels = [0, 0, 0, 0, 0] }) => plate(
    canvas(width, height, p => {
      microphone(p, levels[4]);
      meter(p, height, levels);
    }).ports({ output: "sound" }),
    field("device", { label: "" }),
  ),
});
