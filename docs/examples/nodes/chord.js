import { choice, createSound, input, number, output, sound, ui, setting } from "@gemma/core";

const chords = { Major: [1, 5 / 4, 3 / 2], Minor: [1, 6 / 5, 3 / 2] };

export default {
  name: "Chord",
  description: "Three tones together",
  accent: "#f0a35e",
  settings: { kind: setting(choice(...Object.keys(chords)), "Major") },
  inputs: { pitch: input(number({ unit: "Hz" }), 220, "The lowest tone, in hertz.") },
  outputs: { sound: output(sound(), "The chord.") },
  execute({ inputs: { pitch }, config }) {
    if (pitch === null) return null;
    const tones = chords[config.kind].map(ratio =>
      createSound("tone", { tone: "sine", frequency: pitch * ratio }));
    return { sound: createSound("mix", { from: tones, levels: [0.4, 0.3, 0.3] }) };
  },
  display: () => [
    ui.number("pitch", { min: 20, max: 2000 }),
    ui.ports(ui.select("kind"), { output: "sound" }),
  ],
};
