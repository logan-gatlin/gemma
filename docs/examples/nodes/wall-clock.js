import { number, output, ui } from "@gemma/core";

export default {
  name: "Wall Clock",
  description: "The hour and the minute in the world",
  outputs: {
    hour: output(number(), "The hour, from 0 to 23."),
    minute: output(number(), "The minute, from 0 to 59."),
  },
  execute({ realTime }) {
    const now = new Date(realTime());
    return { hour: now.getHours(), minute: now.getMinutes() };
  },
  display({ output }) {
    const two = number => String(number ?? "--").padStart(2, "0");
    return [
      ui.ports(ui.readout(two(output("hour"))), { output: "hour" }),
      ui.ports(ui.readout(two(output("minute"))), { output: "minute" }),
    ];
  },
};
