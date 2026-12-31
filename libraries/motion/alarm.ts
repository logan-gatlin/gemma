import type { Seconds } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { countdown } from "./alarm-face.ts";
import { internal } from "@gemma/core/internal.ts";
import { Transport } from "./transport.ts";

const swing = 0.3, near = 1e-9;

type Row = {
  /** How long it counts down, in seconds. */
  duration: Seconds<0>;
  /** Starts a run when this turns on, and repeats it while it stays on. */
  start?: boolean;
  /** Stops the run and sets it back while this is on. */
  reset?: boolean;
};

type Result = {
  /** On from the end until it starts again or is reset. */
  ringing: boolean;
  /** The seconds left until it rings. */
  remaining: number | undefined;
};

export default class Alarm {
  static meta = {
    accent: "#ffbc73",
    name: "Alarm", description: "Ring after a time. Hold Start to repeat",
    tags: ["timer", "boolean", "clock", "alarm", "countdown", "pulse", "loop", "window"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="9" cy="9.5" r="6"/>
      <path d="M9 6v3.5l2.5 1.5M5 14l-1.5 2.5M13 14l1.5 2.5M1.4 5Q1.7 2 5 1.4M13 1.4Q16.3 2 16.6 5"/>
    </svg>`,
  };
  static [internal] = { starts: "start" };
  keys = new Transport();
  start?: boolean;
  reset?: boolean;
  private due?: number;
  private rang?: number;
  private rings = false;
  duration: Seconds<0> = 1;

  execute(row: Row): Result {
    const { held, pressed, reset } = this.keys.read(row), { duration } = row;
    let { due, rang } = this;
    if (reset) {
      this.due = this.rang = undefined;
      this.rings = false;
      return { ringing: false, remaining: undefined };
    }
    const starts = pressed || held, now = starts || due !== undefined ? performance.now() / 1000 : 0;
    const expired = due !== undefined && due <= now + near ? due : undefined;
    if (starts && (pressed || due === undefined)) {
      due = duration ? now + duration : undefined;
      rang = expired !== undefined || !duration ? now : undefined;
    } else if (expired !== undefined) {
      rang = now;
      if (held && duration) {
        const late = (now - expired) % duration;
        due = now + duration - (late >= duration - near ? 0 : late);
      } else due = undefined;
    }
    this.due = due;
    this.rang = rang;
    this.rings = rang !== undefined && (due === undefined || now - rang < swing - near);
    return {
      ringing: rang !== undefined && (due === undefined || rang === now),
      remaining: due !== undefined ? due - now : rang === undefined ? undefined : 0,
    };
  }

  display(given: Partial<Row>, output?: Result) {
    const { remaining = null, ringing = null } = output ?? {};
    return plate(countdown(remaining, ringing, this.rings), field("duration"), ...this.keys.display(given, 248));
  }
}
