import { choice, input, number, output, ui } from "@gemma/core";

const ways = { Clock: ["hours", "minutes"], Days: ["days"] };
const worth = { days: 86400, hours: 3600, minutes: 60 };

export default {
  name: "Seconds In",
  description: "How many seconds a time has",
  config: { way: "Clock" },
  validate: { way: choice(...Object.keys(ways)) },
  inputs: ({ config }) =>
    Object.fromEntries(ways[config.way].map(name => [name, input(number(), 1)])),
  outputs: { seconds: output(number(), "The time in seconds.") },
  execute({ inputs }) {
    const parts = Object.entries(inputs);
    if (parts.some(([, value]) => value === null)) return null;
    return { seconds: parts.reduce((sum, [name, n]) => sum + n * worth[name], 0) };
  },
  display({ config, output }) {
    return [
      ui.select("way", { options: Object.keys(ways) }),
      ...ways[config.way].map(name => ui.number(name, { min: 0 })),
      ui.ports(ui.readout(output("seconds")), { output: "seconds" }),
    ];
  },
};
