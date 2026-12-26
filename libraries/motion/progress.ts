import { input, instruments, node, number, output, ui, delta } from "@gemma/core";
import { keys } from "./transport.ts";

const panelWidth = 228, near = 1e-9;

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
  settings: keys.settings,
  inputs: {
    duration: input(number({ min: 0, unit: "s" }), 1, "How long a run takes, in seconds."),
    ...keys.inputs,
  },
  outputs: { progress: output(number(), "How far the run has come, from 0 to 1.") },
  execute({ duration, ...given }, { began = null, duration: before, progress, ...last }) {
    const { held, pressed, reset } = keys.read(given, last), starts = pressed || held && began === null, idle = duration === null ? null : 0;
    if (reset || began === null && !starts) return { began: null, progress: idle };
    if (duration === null) return { began: starts ? performance.now() / 1000 : began, progress: null };
    if (progress === 1 && !held && !starts && duration === before) return;
    const now = performance.now() / 1000, first = starts ? now : began, length = Math.max(delta(), duration), ran = now - first;
    if (ran < length - near) return { began: first, progress: ran / length };
    if (!held) return { began: first, progress: 1 };
    const over = ran % length, rest = over < near || over >= length - near ? 0 : over;
    return { began: now - rest, progress: rest / length };
  },
  display: context => [
    bar(context.outputs.progress),
    ui.number("duration", { min: 0.001 }),
    keys.display(context, panelWidth),
  ],
});
