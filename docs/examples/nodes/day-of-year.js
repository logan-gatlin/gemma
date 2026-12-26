import { number, output, ui, setting } from "@gemma/core";

const day = 86_400_000;

export default {
  name: "Day of Year",
  description: "Count the days since New Year, and the days that are left",
  accent: "#7bbcff",
  settings: {
    day: setting(number(), 24),
    month: setting(number(), 12),
    year: setting(number(), 2026),
  },
  outputs: {
    past: output(number(), "The number of the day, 1 on New Year's Day."),
    left: output(number(), "How many days of the year are left."),
  },
  execute({ config }) {
    const begin = Date.UTC(config.year, 0, 1), end = Date.UTC(config.year + 1, 0, 1);
    const past = (Date.UTC(config.year, config.month - 1, config.day) - begin) / day + 1;
    return { past, left: (end - begin) / day - past };
  },
  display({ outputs }) {
    const whole = { format: "integer", label: "" };
    return [
      ui.row([
        ui.number("day", { ...whole, min: 1, max: 31 }),
        ui.number("month", { ...whole, min: 1, max: 12 }),
        ui.number("year", { ...whole, min: 1900, max: 2100, width: 84 }),
      ], { gap: "tight" }),
      ui.column([
        ui.ports(ui.readout(outputs.past, { height: 40 }), { output: "past" }),
        ui.ports(ui.readout(outputs.left, { height: 40 }), { output: "left" }),
      ], { gap: "joined" }),
    ];
  },
};
