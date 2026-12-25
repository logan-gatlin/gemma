import { boolean, input, number, ui } from "@gemma/core";
import { countdown } from "./alarm-face.js";
import { keys } from "./transport.js";

export default {
  accent: "#ffbc73",
  name: "Alarm", description: "Ring after a time. Hold Start to repeat",
  tags: ["boolean", "clock", "alarm", "countdown", "timer", "pulse", "window", "loop"],
  stateful: true,
  config: keys.config,
  inputs: {
    duration: input(number(), 1, "How long it counts down, in seconds."),
    ringDuration: input(number(), 0.1, "How long it rings at the end, in seconds."),
    ...keys.inputs,
  },
  outputs: {
    ringing: [boolean(), "On while it rings."],
    remaining: [number(), "The seconds left until it rings."],
  },
  execute(context) {
    const { inputs: { duration, ringDuration }, previous, tick, simulationHz, ticksFor, saveState, rest } = context;
    const { held, pressed, reset } = keys.read(context), prior = previous?.state ?? { due: null, until: 0 };
    if (reset) {
      if (previous?.state) saveState(null);
      rest();
      return { ringing: false, remaining: null };
    }
    let { due, until } = prior, ended = due !== null && due <= tick;
    if (ended) due = null;
    if (duration !== null && (pressed || held && due === null)) {
      due = tick + ticksFor(duration);
      if (due === tick) [due, ended] = [null, true];
    }
    if (ended && ringDuration !== null) until = Math.max(until, tick + Math.max(1, ticksFor(ringDuration)));
    if (due !== prior.due || until !== prior.until) saveState({ due, until });
    if (due === null && tick >= until) rest();
    return { ringing: tick < until, remaining: due === null ? null : (due - tick) / simulationHz };
  },
  display: context => [
    ui.ports(countdown(context), { output: "remaining" }),
    ui.number("duration", { format: "duration", min: 0 }),
    ui.ports(ui.number("ringDuration", { format: "duration", min: 0.001 }), { input: "ringDuration", output: "ringing" }),
    keys.display(context, 248),
  ],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9.5" r="6"/>
    <path d="M9 6v3.5l2.5 1.5M5 14l-1.5 2.5M13 14l1.5 2.5M1.4 5Q1.7 2 5 1.4M13 1.4Q16.3 2 16.6 5"/>
  </svg>`,
};
