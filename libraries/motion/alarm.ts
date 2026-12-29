import { boolean, input, number, output } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { node } from "@gemma/core/internal.ts";
import { countdown } from "./alarm-face.ts";
import { keys } from "./transport.ts";

const swing = 0.3, near = 1e-9;

export default node({
  accent: "#ffbc73",
  name: "Alarm", description: "Ring after a time. Hold Start to repeat",
  tags: ["timer", "boolean", "clock", "alarm", "countdown", "pulse", "loop", "window"],
  settings: keys.settings, starts: "start",
  inputs: {
    duration: input(number({ min: 0, unit: "s" }), 1, "How long it counts down, in seconds."),
    ...keys.inputs,
  },
  outputs: {
    ringing: output(boolean(), "On from the end until it starts again or is reset."),
    remaining: output(number(), "The seconds left until it rings."),
  },
  execute({ duration, ...given }, { due = null, rang = null, ...last }: { readonly due?: number | null; readonly rang?: number | null }) {
    const { held, pressed, reset } = keys.read(given, last);
    if (reset) return { due: null, rang: null, rings: false, ringing: false, remaining: null };
    const starts = duration !== null && (pressed || held), now = starts || due !== null ? performance.now() / 1000 : 0;
    const expired = due !== null && due <= now + near ? due : null;
    if (starts && (pressed || due === null)) {
      due = duration ? now + duration : null;
      rang = expired !== null || !duration ? now : null;
    } else if (expired !== null) {
      rang = now;
      if (held && duration) {
        const late = (now - expired) % duration;
        due = now + duration - (late >= duration - near ? 0 : late);
      } else due = null;
    }
    return {
      due, rang, rings: rang !== null && (due === null || now - rang < swing - near),
      ringing: rang !== null && (due === null || rang === now), remaining: due !== null ? due - now : rang === null ? null : 0,
    };
  },
  display: (given, { remaining = null, ringing = null, rings }) => plate(countdown(remaining, ringing, rings), field("duration"), ...keys.display(given, 248)),
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9.5" r="6"/>
    <path d="M9 6v3.5l2.5 1.5M5 14l-1.5 2.5M13 14l1.5 2.5M1.4 5Q1.7 2 5 1.4M13 1.4Q16.3 2 16.6 5"/>
  </svg>`,
});
