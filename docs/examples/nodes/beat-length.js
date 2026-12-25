import { number, output, ui } from "@gemma/core";

export default {
  name: "Beat Length",
  description: "How long one beat of a rhythm lasts",
  accent: "#d9a656",
  config: { tempo: 90 },
  outputs: { seconds: output(number(), "The time from one beat to the next.") },
  execute: ({ config }) => ({ seconds: 60 / config.tempo }),
  actions: {
    take: ({ value }) => (value > 0 ? { tempo: 60 / value } : {}),
  },
  display({ outputs }) {
    return [
      ui.number("tempo", { unit: "/min", min: 1, max: 600, step: 1 }),
      ui.ports(ui.readout(outputs.seconds, { unit: "s" }), { output: "seconds" }),
    ];
  },
};
