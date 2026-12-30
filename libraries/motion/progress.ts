import { all, type Seconds } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { internal } from "@gemma/core/internal.ts";
import { Transport } from "./transport.ts";

const panelWidth = 228, near = 1e-9;

function bar(progress: number | null) {
  return canvas(panelWidth, 42, p => {
    const left = 13, travel = panelWidth - 82;
    p.rect(0, 0, panelWidth, 42, "glass");
    p.rect(left, 13, travel, 11, { radius: 2, fill: "faint" });
    if (progress) p.rect(left, 13, travel * progress, 11, { radius: 2, fill: "cable" });
    for (let i = 0; i <= 10; i++) {
      const x = left + travel * i / 10;
      p.path([[x, 27], [x, i % 5 ? 29 : 32]], { stroke: "quiet" });
    }
    p.show(progress === null ? null : Math.floor(progress * 100 + near) + "%", panelWidth - 65, 0, 54, 42, { color: "cable", size: 18, align: "end" });
  }).ports({ output: "progress" });
}

type Row = {
  /** How long a run takes, in seconds. */
  duration: Seconds<0> | null;
  /** Starts a run when this turns on, and repeats it while it stays on. */
  start?: boolean | null;
  /** Stops the run and sets it back while this is on. */
  reset?: boolean | null;
};

type Result = {
  /** How far the run has come, from 0 to 1. */
  progress: number | null;
};

export default class Progress {
  static meta = {
    name: "Progress", accent: "#ffbc73",
    description: "Run from 0 to 1. Hold Start to repeat",
    tags: ["loop", "animation", "timer", "playhead", "trigger", "reset", "duration", "repeat", "tween", "loopout", "ramp", "linear", "0 to 1", "over time", "seconds"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 14.5h3L13 5.5h3.5M9 1.5v15"/><circle cx="9" cy="9.8" r="2" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  static [internal] = { starts: "start" };
  keys = new Transport();
  start?: boolean;
  reset?: boolean;
  private runs: ({ began: number; duration: number | null; done: boolean } | undefined)[] = [];
  duration: Seconds<0> = 1;

  execute(given: readonly Row[]): Result[] {
    const read = this.keys.read(given.length);
    this.runs.length = given.length;
    return given.map((row, i) => {
      const { held, pressed, reset } = read(row, i), { duration } = row, run = this.runs[i];
      if (reset || !run && !pressed && !held) {
        this.runs[i] = undefined;
        return { progress: duration === null ? null : 0 };
      }
      if (!pressed && !held && run?.done && duration === run.duration) return { progress: 1 };
      const now = performance.now() / 1000, began = pressed || !run ? now : run.began;
      const elapsed = now - began, done = duration !== null && elapsed >= duration - near;
      this.runs[i] = { began, duration, done };
      if (duration === null) return { progress: null };
      if (!done) return { progress: elapsed / duration };
      if (!held || !duration) return { progress: 1 };
      const over = elapsed % duration, rest = over < near || over >= duration - near ? 0 : over;
      this.runs[i] = { began: now - rest, duration, done: false };
      return { progress: rest / duration };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Progress>(), progress = outputs[index]?.progress ?? null;
    return plate(bar(progress), field("duration"), ...this.keys.display(given, panelWidth));
  }
}
