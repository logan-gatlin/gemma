import { createSound, input, number, output, sound, string, ui } from "@gemma/core";
import { openSound } from "@gemma/core/internal.ts";

export default {
  name: "Play File",
  description: "Play a sound file over and over",
  accent: "#f0a35e",
  inputs: { file: input(string(), "", "The path of the sound file.") },
  outputs: {
    sound: output(sound(), "The sound of the file."),
    length: output(number(), "How long it lasts, in seconds."),
  },
  execute(given) {
    if (!given.file) return null;
    const file = openSound(given.file);
    if (!file) return null;
    const position = performance.now() / 1000 % file.seconds;
    const clip = createSound("clip", { file: given.file, position, loop: true });
    return { sound: clip, length: file.seconds };
  },
  display({ outputs }) {
    const pick = ui.file("file", { filters: [["Sounds", ["wav", "mp3", "ogg", "flac"]]] });
    return [
      ui.ports(ui.textLine("file", { press: pick }), { input: "file", output: "sound" }),
      ui.ports(ui.readout(outputs.length), { output: "length" }),
    ];
  },
};
