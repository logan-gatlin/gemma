import { all, type Seconds } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { hourglass, period } from "./hourglass.ts";

interface Change<T> { readonly at: number; readonly value: T | null }
const near = 1e-9;

class Queue<T> {
  value: T | null = null;
  came: T | null = null;
  flow: { start: number; end: number } | null = null;
  changes: Change<T>[] = [];
  first = 0;

  advance(value: T | null, delay: number) {
    if (value === this.came && !this.flow) return this.value;
    const now = performance.now() / 1000;
    const start = this.flow && now < this.flow.end ? this.flow.start : now;
    if (value !== this.came) {
      this.changes.push({ at: now, value });
      this.came = value;
    }
    const newest = this.changes.at(-1);
    const end = newest ? start + Math.ceil((newest.at + delay - start) / period - near) * period : this.flow?.end ?? now;
    while (this.first < this.changes.length) {
      const next = this.changes[this.first];
      if (next.at + delay > now + near) break;
      this.value = next.value;
      delete this.changes[this.first++];
      if (this.value === true) break;
    }
    if (this.first * 2 >= this.changes.length) {
      this.changes.splice(0, this.first);
      this.first = 0;
    }
    this.flow = this.changes.length || now < end ? { start, end } : null;
    return this.value;
  }
}

type Row<T> = {
  /** The value to delay. */
  value: T | null;
  /** How much later it comes out, in seconds. */
  delay: Seconds<0> | null;
};

type Result<T> = {
  /** The value as it was that long ago. */
  value: T | null;
};

export default class Delay<T> {
  static meta = {
    accent: "#ffbc73",
    name: "Delay",
    description: "Pass every change on after a time",
    tags: ["lag", "wait", "later", "transport", "feedback"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3 2h12M3 16h12M4.5 2v2.5L9 9l4.5-4.5V2M4.5 16v-2.5L9 9l4.5 4.5V16M7 14h4"/>
    </svg>`,
  };
  delay: Seconds<0> = 0.1;

  private queues: (Queue<T> | undefined)[] = [];

  execute(given: readonly Row<T>[]): Result<T>[] {
    this.queues.length = given.length;
    return given.map(({ value, delay }, i) => {
      if (delay === null) {
        this.queues[i] = undefined;
        return { value: null };
      }
      return { value: (this.queues[i] ??= new Queue<T>()).advance(value, delay) };
    });
  }

  display() {
    const flow = this.queues[all().index]?.flow ?? null;
    return plate(hourglass(flow).ports({ input: "value", output: "value" }), field("delay").width(148));
  }
}
