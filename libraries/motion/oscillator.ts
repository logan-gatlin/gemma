import { type Span, type Hertz } from "@gemma/core";
import { plate } from "@gemma/ui";
import { dial } from "./dial.ts";
import { pendulum } from "./pendulum.ts";

type Row = {
  /** How many swings there are in a second. */
  rate: Hertz & Span<0, 2>;
};

type Result = {
  /** The swinging number, from 0 to 1. */
  value: number;
};

export default class Oscillator {
  static meta = {
    name: "Oscillator",
    description: "Swing smoothly between 0 and 1",
    tags: ["pulse", "time", "sine", "swing", "wave", "signal", "lfo", "oscillate", "back and forth", "ping pong", "up and down", "blink", "flash", "strobe", "sine wave"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5 1.8h8M9 1.8v8M1.8 9.6a9 9 0 0 0 2.3 4.2M16.2 9.6a9 9 0 0 1-2.3 4.2"/>
      <circle cx="9" cy="12.6" r="3" fill="currentColor" stroke="none"/>
    </svg>`,
    accent: "#7bbcff",
  };
  private cycle?: { rate: number; phase: number; start: number; since: number };
  rate: Hertz & Span<0, 2> = 0.5;

  execute({ rate }: Row): Result {
    const at = performance.now() / 1000;
    const { rate: before = rate, start = 0, since = 0 } = this.cycle ?? {};
    const phase = (start + before * (at - since)) % 1;
    this.cycle = rate === before ? { rate, phase, start, since } : { rate, phase, start: phase, since: at };
    return { value: (1 - Math.cos(2 * Math.PI * phase)) / 2 };
  }

  display({ rate }: Partial<Row>, output?: Result) {
    const value = output?.value ?? null;
    const phase = this.cycle?.phase ?? 0;
    return plate(pendulum(value, rate ?? null, phase).ports({ output: "value" }), dial("rate", rate ?? null, [0, 2], 0.01));
  }
}
