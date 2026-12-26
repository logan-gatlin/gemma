import { input, number, output } from "@gemma/core";

export default {
  name: "Rise",
  description: "Goes from 0 to 1 once, and stays there",
  accent: "#f0a35e",
  inputs: { duration: input(number(), 4, "How long the way takes, in seconds.") },
  outputs: { progress: output(number(), "How far it has come, from 0 to 1.") },
  execute({ duration }) {
    if (duration === null) return null;
    return { progress: duration > 0 ? Math.min(1, performance.now() / 1000 / duration) : 1 };
  },
};
