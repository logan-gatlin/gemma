import { input, instruments, number, ui } from "@gemma/core";

const waveform = (rate, seconds) => (1 - Math.cos(2 * Math.PI * rate * seconds)) / 2;

export default {
  housing: "console",
  name: "Pulse",
  inputs: { rate: input(number(), 0.5) },
  outputs: { value: number() },
  execute({ inputs: { rate } }) {
    if (rate === null) return null;
    return { value: waveform(rate, performance.now() / 1000) };
  },
  display(context) {
    const rate = instruments.sample(context, "rate");
    const swing = instruments.pendulum(context.output("value"), rate, rate * performance.now() / 1000);
    return [
      ui.ports(swing, { output: "value" }),
      instruments.encoder(context, "rate", { min: 0, max: 2, step: 0.01, unit: "Hz", output: false }),
    ];
  },

  description: "Oscillate smoothly between 0 and 1",
  tags: ["time", "oscillator", "swing", "wave", "sine", "signal"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5 1.8h8M9 1.8v8M1.8 9.6a9 9 0 0 0 2.3 4.2M16.2 9.6a9 9 0 0 1-2.3 4.2"/>
    <circle cx="9" cy="12.6" r="3" fill="currentColor" stroke="none"/>
  </svg>`,
  accent: "#7bbcff",
};
