import { plugged, wrapped } from "@gemma/core/internal.ts";
import { plate } from "@gemma/ui";
import { perBeat, row, steps } from "./pads.ts";

const pace = 120 / 60_000;

type Row = {
  /** How far a bar of four beats has come, counted in beats, instead of running by itself. */
  position?: number;
};

type Result = {
  /** On for the first half of each step whose pad is lit. */
  on: boolean;
};

export default class StepSequencer {
  static meta = {
    name: "Step Sequencer", accent: "#ffbc73",
    description: "Sixteen pads that say when something strikes",
    tags: ["drum machine", "steps", "sequencer", "pattern", "rhythm", "beat", "bar", "sixteenth", "pads", "groovebox", "808", "trigger", "gate", "hit", "kick", "snare", "hi-hat", "blink", "loop", "music"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <rect x="2" y="2" width="5.6" height="5.6" rx="1.2" fill="currentColor"/><rect x="10.4" y="2" width="5.6" height="5.6" rx="1.2"/><rect x="2" y="10.4" width="5.6" height="5.6" rx="1.2"/><rect x="10.4" y="10.4" width="5.6" height="5.6" rx="1.2" fill="currentColor"/>
    </svg>`,
  };
  pads: readonly boolean[] = Array.from({ length: steps }, (_, i) => i % perBeat === 0);

  execute({ position }: Row): Result | undefined {
    if (position === undefined && plugged("position")) return;
    position ??= performance.now() * pace;
    const at = wrapped(Math.round(position * perBeat * 1e6) / 1e6, steps), step = Math.floor(at);
    return { on: this.pads[step] === true && at - step < 0.5 };
  }

  display({ position = performance.now() * pace }: Partial<Row>, output?: Result) {
    const on = output?.on;
    const step = on === undefined ? null : Math.floor(wrapped(Math.round(position * perBeat * 1e6) / 1e6, steps));
    return plate(row(this.pads, step, on === true));
  }
}
