import { boolean, input, instruments, number, role, ui } from "@gemma/core";

export default {
  accent: "#ffbc73",
  name: "Alarm", description: "Count down once on Start, or repeat while held",
  tags: ["boolean", "clock", "alarm", "countdown", "timer", "pulse", "window", "loop"],
  stateful: true,
  inputs: {
    time: input(number(), 1), width: input(number(), 100),
    start: role("optional", boolean()), reset: role("optional", boolean()),
  },
  config: { startPressed: false, resetPressed: false },
  validate: { width: x => Number.isFinite(x) && x > 0 },
  outputs: { value: boolean(), remaining: number() },
  labels: { inputs: { width: "Ring for" }, outputs: { value: "Ringing", remaining: "Time left" } },
  execute({ inputs, config, previous, tick, simulationHz, ticksForMs, saveState }) {
    const { time, width } = inputs;
    const prior = previous?.state;
    if (inputs.reset || config.resetPressed) {
      if (prior) saveState(null);
      return { value: false, remaining: null };
    }

    const { due: lastDue = null, until: lastRing = 0 } = prior ?? {};
    let due = lastDue, until = lastRing;
    let finished = due === tick;
    if (finished) due = null;
    if (due === null && (inputs.start || config.startPressed) && time != null) {
      if (time <= 0) finished = true;
      else {
        const nearest = Math.round(time * simulationHz);
        due = tick + (time > nearest / simulationHz ? nearest + 1 : nearest);
      }
    }
    if (finished && width != null) {
      if (!(width > 0)) throw RangeError("Ring for must be positive");
      until = Math.max(until, tick + ticksForMs(width));
    }
    if ((due !== null && !Number.isSafeInteger(due)) || !Number.isSafeInteger(until))
      throw RangeError("Alarm exceeds simulation time range");
    if (due !== lastDue || until !== lastRing) saveState({ due, until });
    return {
      value: tick < until,
      remaining: due === null ? null : (due - tick) / simulationHz,
    };
  },
  display(context) {
    const key = (port, red) => {
      const binding = port + "Pressed";
      const down = context.config[binding] || context.ports[port].value === true;
      return ui.ports(instruments.momentaryKey(binding, down, port, { width: 248, red }), { input: port });
    };
    return [
      instruments.alarm(context),
      instruments.number(context, "width", { format: "duration", min: 0.001 }),
      key("start", true),
      key("reset", false),
    ];
  },
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9.5" r="6"/>
    <path d="M9 6v3.5l2.5 1.5M5 14l-1.5 2.5M13 14l1.5 2.5M1.4 5Q1.7 2 5 1.4M13 1.4Q16.3 2 16.6 5"/>
  </svg>`,
};
