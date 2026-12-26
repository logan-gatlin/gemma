import { createSound, input, instruments, number, output, sound, ui } from "@gemma/core";

export default {
  name: "Hum",
  description: "One tone",
  accent: "#f0a35e",
  inputs: { pitch: input(number({ unit: "Hz" }), 220, "How high the tone is, in hertz.") },
  outputs: { sound: output(sound(), "The tone.") },
  execute({ inputs }) {
    if (inputs.pitch === null) return null;
    const tone = createSound("tone", { tone: "triangle", frequency: inputs.pitch });
    return { sound: tone };
  },
  display(context) {
    const knob = instruments.encoder(context, "pitch", { min: 50, max: 800 });
    return [ui.ports(knob, { input: "pitch", output: "sound" })];
  },
};
