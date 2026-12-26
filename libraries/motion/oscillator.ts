import { input, instruments, node, number, output, ui } from "@gemma/core";
import { pendulum } from "./pendulum.ts";

export default node({
  name: "Oscillator",
  inputs: { rate: input(number({ span: [0, 2], unit: "Hz" }), 0.5, "How many swings there are in a second.") },
  outputs: { value: output(number(), "The swinging number, from 0 to 1.") },
  execute({ rate }, { rate: before = rate, start = 0, since = 0 }) {
    const at = performance.now() / 1000, phase = (start + (before ?? 0) * (at - since)) % 1;
    return { value: rate === null ? null : (1 - Math.cos(2 * Math.PI * phase)) / 2, phase, ...rate !== before && { start: phase, since: at } };
  },
  display(context, { phase = 0 }) {
    const swing = pendulum(context.outputs.value, instruments.sample(context, "rate"), phase);
    return [
      ui.ports(swing, { output: "value" }),
      ui.ports(instruments.encoder(context, "rate", { min: 0, step: 0.01 }), { input: "rate" }),
    ];
  },

  description: "Swing smoothly between 0 and 1",
  tags: ["pulse", "time", "sine", "swing", "wave", "signal", "lfo", "oscillate", "back and forth", "ping pong", "up and down", "blink", "flash", "strobe", "sine wave"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5 1.8h8M9 1.8v8M1.8 9.6a9 9 0 0 0 2.3 4.2M16.2 9.6a9 9 0 0 1-2.3 4.2"/>
    <circle cx="9" cy="12.6" r="3" fill="currentColor" stroke="none"/>
  </svg>`,
  accent: "#7bbcff",
});
