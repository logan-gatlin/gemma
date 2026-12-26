import { input, instruments, number, string, ui, setting } from "@gemma/core";
import { signal } from "@gemma/core/internal.ts";

export default {
  name: "Forecast",
  settings: { address: setting(string(), "http://localhost:8000/forecast") },
  display: () => [
    instruments.springKeys([[ui.again(), "Refresh"]]),
    ui.readout({ output: "text" }, { label: "Forecast" }),
  ],
  inputs: { day: input(number(), 0) },
  outputs: { text: string() },
  async execute({ day, address }) {
    const response = await fetch(`${address}?day=${day}`, { signal: signal() });
    if (!response.ok) throw Error(`The server answered ${response.status}`);
    return { text: await response.text() };
  },
};
