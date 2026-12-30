import { plugged } from "@gemma/core/internal.ts";
import { all } from "@gemma/core";
import { canvas, plate, travel } from "@gemma/ui";
import { reading } from "./reading.ts";

const width = 212, height = 136, center = width / 2, valve = 65;

type Row<T> = {
  /** The value to follow and keep. */
  value: T | null;
  /** Follows the value while this is on, and keeps the last one while it is off. */
  open: boolean | null;
};

type Result<T> = {
  /** Empty until first opened, then the live value while open or the last one while closed. */
  value: T | null;
};

export default class Hold<T> {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6 3H2v4m10-4h4v4M2 11v4h4m10-4v4h-4M7 7v4m4-4v4"/>
    </svg>`,
    accent: "#61e3c2",
    name: "Hold",
    description: "Let a value through while Open is on, and keep the last one otherwise",
    tags: ["capture", "latch", "sample", "freeze", "pause", "tracking lost", "dropout", "last position", "missing value", "last known", "presence"],
  };
  open = false;

  private held: (T | null)[] = [];

  execute(given: readonly Row<T>[]): Result<T>[] {
    this.held.length = given.length;
    return given.map(({ value, open }, i) => {
      if (open) this.held[i] = value;
      return { value: this.held[i] ?? null };
    });
  }

  display({ value, open }: Row<T>) {
    const view = all<Hold<T>>(), { value: kept } = view.outputs[view.index] ?? {};
    const wired = plugged("value"), live = open === true && wired, gap = live ? 0 : 8;
    const turn = travel("valve", open === true ? 1 : 0) * 0.47 * Math.PI, across = Math.cos(turn) * 25, up = Math.sin(turn) * 25;
    const face = canvas(width, height, p => {
      p.rect(center - 30, 30, 60, 70, "steel");
      p.rect(center - 25, 30, 50, 70, ["#101a1d", "#22363b", 90]);
      for (const x of [center - 13, center + 13]) {
        p.path(`M${x} 40V${valve - gap}`, { stroke: wired ? "cable" : "faint", width: 2 });
        p.path(`M${x} ${valve + gap}V88m-5 -6l5 6l5 -6`, { stroke: live ? "cable" : "faint", width: 2 });
      }
      p.path([[center - across, valve + up], [center + across, valve - up]], { stroke: "steel", width: 8 });
      p.circle(center, valve, 9, { fill: "handle", onPress: { open: !open } });
      p.rect(center - 32, 34, 64, 62, { onPress: { open: !open } });
      p.rect(0, 0, width, 34, "glass");
      reading(p, value, 10, 17, width - 20, 28, 18);
      p.rect(0, 96, width, 40, "glass");
      reading(p, kept, 10, 116, width - 20, 34, 24, kept == null ? "faint" : live ? "cable" : "hand");
    });
    return plate(face.ports({ input: "value", at: 17 / height }).ports({ input: "open", at: valve / height }).ports({ output: "value", at: 116 / height }));
  }
}
