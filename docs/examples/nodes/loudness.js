import { input, instruments, number, output, sound, ui } from "@gemma/core";
import { listen } from "@gemma/core/internal.ts";

function meter(level) {
  return instruments.screen(26, ({ draw, width, height }) => {
    const color = level > 0.7 ? "#f07b5a" : "#78edcb";
    draw.rect(6, 6, (width - 12) * Math.min(1, level), height - 12, { fill: color });
  });
}

export default {
  name: "Loudness",
  description: "How loud a sound is right now",
  accent: "#f0a35e",
  inputs: { sound: input(sound(), null, "The sound to measure.") },
  outputs: { level: output(number(), "From 0 for silence to 1 for the loudest.") },
  execute({ sound }) {
    const heard = listen(sound);
    if (!heard?.rate) return null;
    const last = heard.samples.slice(-2 * Math.round(heard.rate / 20));
    return { level: Math.max(...last.map(Math.abs)) };
  },
  display({ outputs }) {
    return [ui.ports(meter(outputs.level ?? 0), { input: "sound", output: "level" })];
  },
};
