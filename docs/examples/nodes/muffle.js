import { createSound, input, instruments, number, output, sound, ui } from "@gemma/core";

export default {
  name: "Muffle",
  description: "A sound as if it came through a wall",
  accent: "#f0a35e",
  inputs: {
    sound: input(sound(), null, "The sound to muffle."),
    cut: input(number({ unit: "Hz" }), 400, "Everything above this pitch gets quieter, in hertz."),
  },
  outputs: { sound: output(sound(), "The muffled sound.") },
  execute({ inputs: { sound, cut } }) {
    if (sound === null || cut === null) return null;
    const muffled = createSound("filter", {
      from: sound, pass: "low", frequency: cut, resonance: 0.7,
    });
    return { sound: muffled };
  },
  display(context) {
    const knob = instruments.encoder(context, "cut", { min: 50, max: 4000 });
    return [ui.ports(knob, { input: "cut", output: "sound" })];
  },
};
