import { all, type Seconds } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { countdown } from "./alarm-face.ts";
import { internal } from "@gemma/core/internal.ts";
import { Transport } from "./transport.ts";

const swing = 0.3, near = 1e-9;

type Row = {
  /** How long it counts down, in seconds. */
  duration: Seconds<0> | null;
  /** Starts a run when this turns on, and repeats it while it stays on. */
  start?: boolean | null;
  /** Stops the run and sets it back while this is on. */
  reset?: boolean | null;
};

type Result = {
  /** On from the end until it starts again or is reset. */
  ringing: boolean | null;
  /** The seconds left until it rings. */
  remaining: number | null;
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
  private alarms: { due: number | null; rang: number | null; rings: boolean }[] = [];
  duration: Seconds<0> = 1;

  execute(given: readonly Row[]): Result[] {
    const read = this.keys.read(given.length);
    this.alarms.length = given.length;
    return given.map((row, i) => {
      const { held, pressed, reset } = read(row, i), { duration } = row;
      let { due = null, rang = null } = this.alarms[i] ?? {};
      if (reset) {
        this.alarms[i] = { due: null, rang: null, rings: false };
        return { ringing: false, remaining: null };
      }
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
      this.alarms[i] = { due, rang, rings: rang !== null && (due === null || now - rang < swing - near) };
      return {
        ringing: rang !== null && (due === null || rang === now), remaining: due !== null ? due - now : rang === null ? null : 0,
      };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Alarm>(), { remaining = null, ringing = null } = outputs[index] ?? {};
    return plate(countdown(remaining, ringing, this.alarms[index]?.rings), field("duration"), ...this.keys.display(given, 248));
  }
}
