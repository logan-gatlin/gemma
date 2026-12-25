import { number } from "@gemma/core";

export default {
  name: "Breath",
  outputs: { level: number() },
  execute() {
    return { level: 0.5 };
  },
};
