import { delta, all, type Seconds } from "@gemma/core";
import { plate } from "@gemma/ui";
import { bent, Follower, type Followed, type Target } from "./follow.ts";

const settle = Math.log(100);
const left = (elapsed: number, time: number) => time > 0 ? Math.exp(-settle * elapsed / time) : 0;

type Row<T> = {
  /** The value to follow. */
  value: T | null;
  /** How long it takes to climb to a higher value, in seconds. */
  rise: Seconds<0> | null;
  /** How long it takes to drop to a lower value, in seconds. */
  fall: Seconds<0> | null;
};

type Result<T> = {
  /** The value on its way to the one it follows. */
  result: Followed<T> | null;
};

export default class Smooth<T extends Target> {
  static meta = {
    name: "Smooth", accent: "#7bbcff",
    description: "Follow a value gently",
    tags: ["lag", "filter", "ease", "slew", "envelope", "follower", "low pass", "attack", "release", "glide", "damp", "soften", "average", "noisy", "jitter", "calm", "sensor"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 14.5h3C6 6.5 9 4 16.5 3.5"/><path d="M4.5 10V3.5H8" stroke-width="1.2" opacity=".6"/>
    </svg>`,
  };
  private follower = new Follower();
  rise: Seconds<0> = 0.3;
  fall: Seconds<0> = 0.3;

  execute(given: readonly Row<T>[]): Result<T>[] {
    this.follower.items.length = given.length;
    return given.map((row, i) => this.follower.advance(i, row, ({ gap }, shift) => {
      const time = (gap: number) => (gap < 0 ? row.rise : row.fall) ?? 0, rest = gap * left(delta(), time(gap)) + shift;
      return { gap: time(rest) > 0 ? rest : 0 };
    }));
  }

  display({ value, rise, fall }: Row<T>) {
    return plate(
      this.follower.display(value, all<Smooth<T>>().index),
      bent("rise", rise, (t, reach) => 1 - left(t, reach)),
      bent("fall", fall, left),
    );
  }
}
