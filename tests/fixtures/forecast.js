import { input, instruments, number, string, ui, setting } from "@gemma/core";

export default {
  name: "Forecast",
  settings: { address: setting(string(), "http://localhost:8000/forecast") },
  display: () => [
    instruments.springKeys([[ui.again(), "Refresh"]]),
    ui.readout({ output: "text" }, { label: "Forecast" }),
  ],
  inputs: { day: input(number(), 0) },
  outputs: { text: string() },
  async execute({ inputs, config, signal }) {
    const response = await fetch(`${config.address}?day=${inputs.day}`, { signal });
    if (!response.ok) throw Error(`The server answered ${response.status}`);
    return { text: await response.text() };
  },
};
