import { delta, all, type Percent, type Seconds } from "@gemma/core";
import { plate } from "@gemma/ui";
import { bent, Follower, type Followed, type Target, type Step } from "./follow.ts";

function dampingOf(bounce: number) {
  const loss = -Math.log(bounce);
  return loss === Infinity ? 1 : loss / Math.hypot(Math.PI, loss);
}

function swing({ gap, speed }: Step, bounce: number, turns: number) {
  const damping = dampingOf(bounce), ring = Math.sqrt(1 - damping * damping);
  const phase = 2 * Math.PI * turns, angle = ring * phase, fade = Math.exp(-damping * phase);
  if (!fade || !Number.isFinite(angle)) return { gap: 0, speed: 0 };
  const along = Math.cos(angle), across = ring ? Math.sin(angle) / ring : phase;
  return {
    gap: fade * (gap * along + (speed + damping * gap) * across),
    speed: fade * (speed * along - (damping * speed + gap) * across),
  };
}

type Row<T> = {
  /** The value to follow. */
  value: T | null;
  /** How long it takes to get there, in seconds. */
  settle: Seconds<0> | null;
  /** How far it swings past the value, from 0 to 1. */
  bounce: Percent | null;
};

type Result<T> = {
  /** The value on its way to the one it follows. */
  result: Followed<T> | null;
};

export default class Spring<T extends Target> {
  static meta = {
    name: "Spring", accent: "#7bbcff",
    description: "Follow a value with a bounce",
    tags: ["bouncy", "elastic", "overshoot", "wobble", "jiggle", "ring", "damped", "physics", "bounce", "follow", "ease"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M9 1.5V3l5 1.8-10 3 10 3-10 3L9 15v1.5"/>
    </svg>`,
  };
  private follower = new Follower();
  settle: Seconds<0> = 0.5;
  bounce: Percent = 0.3;

  execute(given: readonly Row<T>[]): Result<T>[] {
    this.follower.items.length = given.length;
    return given.map((row, i) => this.follower.advance(i, row, (state, shift) => {
      const { settle, bounce } = row;
      if (!settle || bounce === null) return null;
      const next = swing(state, bounce, delta() / settle);
      return { gap: next.gap + shift, speed: next.speed };
    }));
  }

  display({ value, settle, bounce }: Row<T>) {
    const start = { gap: 1, speed: 0 }, turns = 2.5;
    return plate(
      this.follower.display(value, all<Spring<T>>().index),
      bent("settle", settle, (t, reach) => 1 - swing(start, 0, t / reach).gap),
      bent("bounce", bounce, (t, b) => 0.5 - 0.5 * swing(start, b, turns * t).gap,
        b => Math.min(1, 0.5 / Math.sqrt(1 - dampingOf(b) ** 2)) / turns),
    );
  }
}
