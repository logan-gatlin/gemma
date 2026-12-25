import { array, createSound, input, literal, number, output, sound, ui, union } from "@gemma/core";

export default {
  name: "Swarm",
  description: "One tone for every number of a list",
  accent: "#f0a35e",
  inputs: { pitches: input(array(union(number(), literal(null))), null, "The tones, in hertz.") },
  outputs: { sound: output(sound(), "All tones together.") },
  execute({ inputs: { pitches } }) {
    if (!pitches) return null;
    const tones = pitches.map((frequency, i) =>
      frequency ? createSound("tone", { tone: "sine", frequency, key: `tone ${i}` }) : null);
    const levels = tones.map(() => 0.2);
    return { sound: createSound("mix", { from: tones, levels, key: "all" }) };
  },
  display({ ports }) {
    const count = ui.readout(`${ports.pitches.value?.filter(Boolean).length ?? 0} tones`);
    return [ui.ports(count, { input: "pitches", output: "sound" })];
  },
};
