import { clamp, input, now, number, output } from "@gemma/core";

export default {
  name: "Rise",
  description: "Goes from 0 to 1 once, and stays there",
  accent: "#f0a35e",
  inputs: { length: input(number(), 4, "How long the way takes, in seconds.") },
  outputs: { progress: output(number(), "How far it has come, from 0 to 1.") },
  lasts: "length",
  execute({ inputs: { length } }) {
    if (length === null) return null;
    return { progress: length > 0 ? clamp(now() / length) : 1 };
  },
};
