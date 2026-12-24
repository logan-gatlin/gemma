import { boolean, input, instruments, number, role, ui } from "@gemma/core";
import * as legacy from "./legacy-progress.js";

const panelWidth = 228;

function bar(progress) {
  const screen = instruments.screen(42, ({ draw, width, text, line }) => {
    const left = 13, travel = width - 80;
    draw.rect(left, 14, travel, 10, { radius: 2, fill: "#364d50" });
    if (progress > 0) {
      draw.rect(left, 14, travel * progress, 10, { radius: 2, fill: instruments.mint });
    }
    for (let i = 0; i <= 10; i++) {
      const x = left + travel * i / 10;
      line(x, 27, x, i % 5 ? 29 : 32, "#89a4a4");
    }
    const label = progress == null ? "—" : Math.floor(progress * 100) + "%";
    text(width - 12, 27, label, progress == null ? "#89a4a4" : instruments.mint, 17, "end");
  }, panelWidth);
  return ui.ports(screen, { output: "progress" });
}

export default {
  name: "Progress", accent: "#ffbc73",
  description: "Run from 0 to 1. Hold Start to repeat",
  tags: ["animation", "timer", "playhead", "trigger", "reset", "duration", "repeat", "loop", "tween"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 14.5h3L13 5.5h3.5M9 1.5v15"/><circle cx="9" cy="9.8" r="2" fill="currentColor" stroke="none"/>
  </svg>`,
  stateful: true,
  config: {
    startPressed: false, resetPressed: false, duration: 1000,
    mode: "hold", reverse: false, loop: false, legacy: false,
  },
  inputs: ({ config }) => ({
    start: role("optional", boolean()),
    reset: role("optional", boolean()),
    duration: input(number(), config.duration),
    ...(config.legacy ? legacy.inputs(config) : {}),
  }),
  validate: { duration: ms => Number.isFinite(ms) && ms > 0 },
  outputs: ({ config }) => ({ progress: number(), ...(config.legacy ? legacy.outputs : {}) }),
  execute(context) {
    const { inputs, config, previous, tick, simulationHz, saveState } = context;
    if (config.legacy) return legacy.execute(context);
    const { start, reset, duration } = inputs;
    const held = start || config.startPressed;
    const pressed = (start && !previous?.inputs.start) ||
      (config.startPressed && !previous?.config.startPressed);
    let first = previous?.state ?? null;
    if (reset || config.resetPressed) first = null;
    else if (pressed || (held && first == null)) first = tick;

    if (duration != null && !(duration > 0)) throw RangeError("Duration must be positive");
    let time = first == null ? 0 : (tick - first) * 1000 / simulationHz;
    if (duration != null && time > 0 && time >= duration - 1e-6) {
      if (held) {
        time %= duration;
        if (time < 1e-6 || time >= duration - 1e-6) time = 0;
        first = tick - time * simulationHz / 1000;
      } else time = duration;
    }
    if (first !== (previous?.state ?? null)) saveState(first);
    return duration == null ? null : { progress: time / duration };
  },
  display(context) {
    const { config, ports, output } = context;
    const key = (port, label, red) => {
      const binding = port + "Pressed";
      const down = config[binding] || ports[port].value === true;
      return ui.ports(instruments.momentaryKey(binding, down, label, { width: panelWidth, red }), { input: port });
    };
    return [
      bar(output("progress")),
      instruments.number(context, "duration", { label: "Duration", format: "duration", min: 0.001 }),
      ui.column([key("start", "Start", true), key("reset", "Reset", false)]),
      ...(config.legacy ? legacy.display(context, panelWidth) : []),
    ];
  },
};
