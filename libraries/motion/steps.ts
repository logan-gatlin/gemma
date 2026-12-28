import { array, boolean, input, node, number, optional, output, setting } from "@gemma/core";
import { wrapped } from "@gemma/core/internal.ts";
import { plate } from "@gemma/ui";
import { perBeat, row, steps } from "./pads.ts";

const pace = 120 / 60_000;

export default node({
  name: "Steps", accent: "#ffbc73",
  description: "Sixteen pads that say when something strikes",
  tags: ["drum machine", "sequencer", "step sequencer", "pattern", "rhythm", "beat", "bar", "sixteenth", "pads", "groovebox", "808", "trigger", "gate", "hit", "kick", "snare", "hi-hat", "blink", "loop", "music"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="2" width="5.6" height="5.6" rx="1.2" fill="currentColor"/><rect x="10.4" y="2" width="5.6" height="5.6" rx="1.2"/><rect x="2" y="10.4" width="5.6" height="5.6" rx="1.2"/><rect x="10.4" y="10.4" width="5.6" height="5.6" rx="1.2" fill="currentColor"/>
  </svg>`,
  settings: { pads: setting(array(boolean(), steps), Array.from({ length: steps }, (_, i) => i % perBeat === 0)) },
  inputs: { position: input(optional(number()), null, "How far a bar of four beats has come, counted in beats, instead of running by itself.") },
  outputs: { on: output(boolean(), "On for the first half of each step whose pad is lit.") },
  execute({ position = performance.now() * pace, pads }) {
    if (position === null) return { on: null, step: null };
    const at = wrapped(Math.round(position * perBeat * 1e6) / 1e6, steps), step = Math.floor(at);
    return { on: pads !== null && pads[step] === true && at - step < 0.5, step };
  },
  display: ({ pads }, { on = null, step = null }) => plate(row(pads ?? [], on === null ? null : step, on === true)),
});
