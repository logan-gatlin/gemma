import { input, instruments, node, number, output, ui } from "@gemma/core";
import { keys } from "./transport.ts";

const panelWidth = 228;

function bar(progress: number | null) {
  const screen = instruments.screen(42, ({ draw, width, text, line }) => {
    const left = 13, travel = width - 80;
    draw.rect(left, 14, travel, 10, { radius: 2, fill: "#364d50" });
    if (progress) {
      draw.rect(left, 14, travel * progress, 10, { radius: 2, fill: instruments.mint });
    }
    for (let i = 0; i <= 10; i++) {
      const x = left + travel * i / 10;
      line(x, 27, x, i % 5 ? 29 : 32, "#89a4a4");
    }
    const label = progress === null ? "—" : Math.floor(progress * 100 + 1e-9) + "%";
    text(label, width - 12, 27, progress === null ? "#89a4a4" : instruments.mint, 17, "end");
  }, panelWidth);
  return ui.ports(screen, { output: "progress" });
}

export default node({
  name: "Progress", accent: "#ffbc73",
  description: "Run from 0 to 1. Hold Start to repeat",
  tags: ["loop", "animation", "timer", "playhead", "trigger", "reset", "duration", "repeat", "tween", "loopout", "ramp", "linear", "0 to 1", "over time", "seconds"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 14.5h3L13 5.5h3.5M9 1.5v15"/><circle cx="9" cy="9.8" r="2" fill="currentColor" stroke="none"/>
  </svg>`,
  types: {} as { state: number },
  remembers: true,
  everyTick: true,
  settings: keys.settings,
  inputs: {
    duration: input(number({ min: 0, unit: "s" }), 1, "How long a run takes, in seconds."),
    ...keys.inputs,
  },
  outputs: { progress: output(number(), "How far the run has come, from 0 to 1.") },
  lasts: "duration",
  execute(context) {
    const { inputs: { duration }, previous, tick, simulationHz, saveState, rest } = context;
    const { held, pressed, reset } = keys.read(context), prior = previous?.state ?? null;
    let first = reset ? null : pressed || held && prior === null ? tick : prior;
    const length = duration === null ? Infinity : Math.max(1, duration * simulationHz);
    let ran = first === null ? 0 : tick - first;
    if (ran > 0 && ran >= length - 1e-6) {
      if (held) {
        ran %= length;
        if (ran < 1e-6 || ran >= length - 1e-6) ran = 0;
        first = tick - ran;
      } else ran = length;
    }
    if (first !== prior) saveState(first);
    if (first === null || duration === null || !held && ran === length) rest();
    return duration === null ? null : { progress: ran / length };
  },
  display: context => [
    bar(context.outputs.progress),
    ui.number("duration", { min: 0.001 }),
    keys.display(context, panelWidth),
  ],
});
