import { input, instruments, number, string, ui } from "@gemma/core";

export default {
  name: "Forecast",
  config: { address: "http://localhost:8000/forecast", refresh: 0 },
  display: [
    instruments.springKeys([[ui.increment("refresh"), "Refresh"]]),
    ui.readout(ui.output("text"), { label: "Forecast" }),
  ],
  inputs: { day: input(number(), 0) },
  outputs: { text: string() },
  async execute({ inputs, config, signal }) {
    const response = await fetch(`${config.address}?day=${inputs.day}`, { signal });
    if (!response.ok) throw Error(`The server answered ${response.status}`);
    return { text: await response.text() };
  },
};
