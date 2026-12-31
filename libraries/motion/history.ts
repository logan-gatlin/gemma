import { delta, type Range, type Step, type Seconds } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { isList, typeOf } from "@gemma/core/internal.ts";
import { between, media } from "./past.ts";
import { track } from "./track.ts";

const page = 64, near = 1e-9;
type Sample<T> = readonly [at: number, value: T];

function sample<T>(samples: Sample<T>[], time: number) {
  let low = 0, high = samples.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (samples[middle][0] <= time + near) low = middle;
    else high = middle - 1;
  }
  const [from, value] = samples[low], [to, next] = samples[low + 1] ?? samples[low], part = (time - from) / (to - from);
  return part > 1e-6 && part < 1 ? between(value, next, part) as T : value;
}

type Row<T> = {
  /** The value to remember. */
  value: T;
  /** How far back the list goes, in seconds. */
  back: Seconds<0, 60>;
  /** How many values the list has, spread evenly over Back. */
  count: Range<1, 1000> & Step<1>;
};

type Result<T> = {
  /** The remembered values, from the oldest to the present one. */
  history: readonly T[];
};

export default class History<T> {
  static meta = {
    name: "History", accent: "#7bbcff",
    description: "List the values that something had lately, from the oldest to the present one",
    tags: ["past", "trail", "memory", "echo", "record", "buffer", "recent", "samples", "log", "trace", "graph", "ghost", "plot", "chart", "seconds"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 13.6v0M5 9.6v0" stroke-width="1.8"/><path d="M8.4 8.2v0" stroke-width="2.8"/><circle cx="13.6" cy="6" r="2.6"/>
    </svg>`,
  };
  private samples: Sample<T>[] = [];
  private seen = 0;
  back: Seconds<0, 60> = 1;
  count: Range<1, 1000> & Step<1> = 10;

  execute({ value, back: span, count }: Row<T>): Result<T> {
    if (media(typeOf("value"))) throw "History keeps numbers, points and texts, not pictures, sounds or meshes";
    const { samples } = this, newest = samples.at(-1), same = newest && value === newest[1];
    const now = same && this.seen - newest[0] >= span ? this.seen : performance.now() / 1000;
    if (!same) {
      const still = now - delta();
      if (newest && newest[0] === now) samples.pop();
      if (newest && still > newest[0] + near && still < now) samples.push([still, newest[1]]);
      samples.push([now, value]);
    }
    let skip = 0;
    while (samples[skip + page]?.[0] <= now - span) skip += page;
    if (skip) samples.splice(0, skip);
    this.seen = now;
    const parts = Math.floor(count) - 1;
    return { history: Array.from({ length: parts + 1 }, (_, i) => sample(samples, now - (parts && span * (parts - i) / parts))) };
  }

  display(_row: Partial<Row<T>>, output?: Result<T>) {
    const history = output?.history ?? null;
    return plate(
      track(history, isList(typeOf("value"))).ports({ input: "value", output: "history" }),
      field("back"), field("count"),
    );
  }
}
