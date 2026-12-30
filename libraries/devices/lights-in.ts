import { all, gp, warn, type Range, type Step } from "@gemma/core";
import { clamp, lightLevels } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { universe, universeField } from "./dmx.ts";

const width = 276, height = 124, edge = 10, foot = 28, across = width - 2 * edge, slots = 64;

type Row = {
  /** Which group of 512 channels, counted from 0 for Art-Net or 1 for sACN. */
  universe?: Range<0, 63999> & Step<1> | null;
};

type Result = {
  /** The highest level from 0 to 1 on each channel among the top priority desks, starting at channel 1. */
  levels: readonly (number | null)[] | null;
  /** On while receiving, off after 2.5 seconds of silence for sACN or 10 seconds for Art-Net. */
  live: boolean | null;
};

export default class LightsIn {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.5 2.5h7l1 5h-9zM9 10v6m-3-3 3 3 3-3"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Lights In",
    description: "Read a universe of channels from a lighting desk",
    tags: ["art-net", "artnet", "sacn", "e1.31", "e131", "streaming acn", "multicast", "lighting", "dmx", "stage", "console", "universe", "input"],
  };
  protocol: "Art-Net" | "sACN" = "sACN";
  universe?: number;
  bank: Range<0, 7> & Step<1> = 0;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ universe: value }) => {
      const frame = value === null ? null : lightLevels(this.protocol, universe(this.protocol, value));
      if (frame?.error) warn(frame.error);
      return { levels: frame?.levels.length ? frame.levels.map(byte => byte / 255) : null, live: frame?.live ?? false };
    });
  }

  display() {
    const { protocol: mode, bank } = this;
    const view = all<LightsIn>(), { levels, live } = view.outputs[view.index] ?? {};
    const count = levels?.length ?? 0, pages = Math.ceil(count / slots), page = clamp(Math.floor(bank), 0, Math.max(0, pages - 1));
    const first = page * slots, shown = Math.min(slots, count - first), top = pages > 1 ? 38 : edge, tall = height - foot - top;
    const step = across / (pages > 1 ? slots : Math.max(shown, 12)), wide = step - (step > 6 ? 2 : 1);
    const board = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (pages > 1) {
        const span = across / pages;
        for (let i = 0; i < pages; i++) {
          const x = edge + i * span;
          p.rect(x, 7, span - 2, 24, { fill: i === page ? "down" : "key", radius: 3, onPress: () => { this.bank = i; } }, () => {
            p.show(i * slots + 1, x, 7, span - 2, 24, { size: 11 });
          });
        }
      }
      for (let i = 0; i < shown; i++) {
        const x = edge + i * step, size = tall * (levels?.[first + i] ?? 0);
        p.rect(x, top, wide, tall, { fill: "faint", radius: 1, opacity: 0.25 });
        if (size) p.rect(x, top + tall - size, wide, size, { fill: live ? "cable" : "hand", radius: Math.min(1, size / 2) });
      }
      if (!count) p.show(null, 0, top, width, tall);
      const y = height - foot;
      p.show(live ? "Live" : count ? "Held" : "No signal", edge, y, 90, foot, { size: 12, align: "start", color: live ? "cable" : "quiet" });
      p.show(mode === "sACN" ? "Clears after 2.5 s" : "Holds after 10 s", 110, y, width - 142, foot, { size: 12, align: "end", color: "quiet" });
      p.show(!!live, width - 28, y, 24, foot);
    });
    const panel = gp.div().relative().size(width, height).child(board);
    for (let i = 0; i < shown; i++) {
      const x = edge + i * step, byte = Math.round((levels?.[first + i] ?? 0) * 255);
      panel.child(gp.div().absolute().left(x).top(top).size(step, tall).opacity(0).hover(look => look.opacity(1)).bg("#ffffff38")
        .child(gp.div().absolute().top(tall + 3).left(edge - x).size(112, foot - 6).bg("#1d272c").color("#ffffff").fontSize(12).center().child(`Ch ${first + i + 1}   ${byte} / 255`)));
    }
    return plate(panel.ports({ output: "levels", at: (top + tall / 2) / height }).ports({ output: "live", at: 1 - foot / 2 / height }),
      field("protocol", { label: "" }), universeField(this.protocol));
  }
}
