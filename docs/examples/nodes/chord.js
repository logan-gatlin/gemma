import { choice, createSound, input, number, output, sound, ui } from "@gemma/core";

const chords = { Major: [1, 5 / 4, 3 / 2], Minor: [1, 6 / 5, 3 / 2] };

export default {
  name: "Chord",
  description: "Three tones together",
  accent: "#f0a35e",
  config: { kind: "Major" },
  validate: { kind: choice(...Object.keys(chords)) },
  inputs: { pitch: input(number(), 220, "The lowest tone, in hertz.") },
  outputs: { sound: output(sound(), "The chord.") },
  execute({ inputs: { pitch }, config }) {
    if (pitch === null) return null;
    const tones = chords[config.kind].map(ratio =>
      createSound("tone", { tone: "sine", frequency: pitch * ratio }));
    return { sound: createSound("mix", { from: tones, levels: [0.4, 0.3, 0.3] }) };
  },
  display: [
    ui.number("pitch", { min: 20, max: 2000, unit: "Hz" }),
    ui.ports(ui.select("kind", { options: Object.keys(chords) }), { output: "sound" }),
  ],
};
