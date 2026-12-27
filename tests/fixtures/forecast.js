import { gp, input, number, string, setting, signal } from "@gemma/core";

export default {
  name: "Forecast",
  settings: { address: setting(string(), "http://localhost:8000/forecast") },
  display: (_, { text }) => gp.text(text).onPress({}),
  inputs: { day: input(number(), 0) },
  outputs: { text: string() },
  async execute({ day, address }) {
    const response = await fetch(`${address}?day=${day}`, { signal: signal() });
    if (!response.ok) throw Error(`The server answered ${response.status}`);
    return { text: await response.text() };
  },
};
