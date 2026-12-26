import { choice, input, number, output, ui, setting } from "@gemma/core";

const ways = { Clock: ["hours", "minutes"], Days: ["days"] };
const worth = { days: 86400, hours: 3600, minutes: 60 };

export default {
  name: "Seconds In",
  description: "How many seconds a time has",
  settings: { way: setting(choice(...Object.keys(ways)), "Clock") },
  inputs: ({ way }) => Object.fromEntries(ways[way].map(name => [name, input(number(), 1)])),
  outputs: { seconds: output(number(), "The time in seconds.") },
  execute(given) {
    const parts = ways[given.way].map(name => [name, given[name]]);
    if (parts.some(([, value]) => value === null)) return null;
    return { seconds: parts.reduce((sum, [name, n]) => sum + n * worth[name], 0) };
  },
  display({ config, outputs }) {
    return [
      ui.select("way"),
      ...ways[config.way].map(name => ui.number(name, { min: 0 })),
      ui.ports(ui.readout(outputs.seconds), { output: "seconds" }),
    ];
  },
};
