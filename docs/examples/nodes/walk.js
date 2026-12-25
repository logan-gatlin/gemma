import { input, number, output, ui } from "@gemma/core";

export default {
  name: "Walk",
  description: "How long a walk takes, with its breaks",
  accent: "#9bd3a6",
  inputs: {
    way: input(number(), 12, "How far it is, in kilometers."),
    speed: input(number(), 4, "How many kilometers in an hour."),
    breaks: input(number(), 0.2, "Which part of the time is a break, from 0 to 1."),
  },
  outputs: { time: output(number(), "How long it takes, in seconds.") },
  execute({ inputs: { way, speed, breaks } }) {
    if ([way, speed, breaks].includes(null)) return null;
    if (speed <= 0 || breaks >= 1) return null;
    return { time: ((way / speed) * 3600) / (1 - breaks) };
  },
  display: [
    ui.number("way", { unit: "km", min: 0, step: 0.5 }),
    ui.number("speed", { unit: "km/h", min: 1, max: 8, step: 0.1 }),
    ui.number("breaks", { format: "percentage", min: 0, max: 0.9, span: [0, 0.9] }),
    ui.readout({ output: "time" }, { format: "duration", size: 24, height: 40 }),
  ],
};
