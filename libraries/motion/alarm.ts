import { boolean, input, instruments, node, number, output, ui } from "@gemma/core";
import { countdown } from "./alarm-face.ts";
import { keys } from "./transport.ts";

interface State { readonly due: number | null; readonly rang: number | null }

const idle: State = { due: null, rang: null }, swing = 0.3;

export default node({
  accent: "#ffbc73",
  name: "Alarm", description: "Ring after a time. Hold Start to repeat",
  tags: ["timer", "boolean", "clock", "alarm", "countdown", "pulse", "loop", "window"],
  types: {} as { state: State; report: boolean },
  remembers: true,
  everyTick: true,
  config: keys.config,
  inputs: {
    duration: input(number(), 1, "How long it counts down, in seconds."),
    ...keys.inputs,
  },
  outputs: {
    ringing: output(boolean(), "On from the end until it starts again or is reset."),
    remaining: output(number(), "The seconds left until it rings."),
  },
  execute(context) {
    const { inputs: { duration }, previous, tick, simulationHz, ticksFor, saveState, report, rest } = context;
    const { held, pressed, reset } = keys.read(context), prior = previous?.state ?? idle;
    let { due, rang } = reset ? idle : prior;
    if (due !== null && due <= tick) [due, rang] = [null, tick];
    if (!reset && duration !== null && (pressed || held && due === null)) {
      due = tick + ticksFor(duration);
      if (due === tick) [due, rang] = [null, tick];
    }
    if (due !== prior.due || rang !== prior.rang) saveState({ due, rang });
    if (due === null) rest();
    report(rang !== null && (due === null || tick - rang < swing * simulationHz));
    return { ringing: rang !== null && (due === null || rang === tick), remaining: due !== null ? (due - tick) / simulationHz : rang === null ? null : 0 };
  },
  display: context => [
    instruments.mount(countdown(context), {}, { remaining: 14, ringing: 14 + instruments.jack }),
    ui.number("duration", { format: "duration", min: 0 }),
    keys.display(context, 248),
  ],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9.5" r="6"/>
    <path d="M9 6v3.5l2.5 1.5M5 14l-1.5 2.5M13 14l1.5 2.5M1.4 5Q1.7 2 5 1.4M13 1.4Q16.3 2 16.6 5"/>
  </svg>`,
});
