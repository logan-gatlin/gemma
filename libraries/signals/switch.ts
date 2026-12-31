import type { Several } from "@gemma/core";
import { loose, plugged, rowKeys } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";
import { reading } from "./reading.ts";

type Index = number | boolean;
function selected(cases: readonly unknown[], index: Index | undefined, manual: number) {
  if (index === undefined) return plugged("index") ? -1 : manual >= 0 ? manual : cases.findIndex(value => value !== undefined);
  const n = typeof index === "boolean" ? Number(index) : index;
  return Number.isSafeInteger(n) && n >= 0 && n < cases.length ? n : -1;
}

type Row<T> = {
  /** Which value passes, counted from 0 at the top. */
  index?: Index;
  /** A picture, number or anything else that the switch can let through. */
  case: Several<T | undefined, 2>;
};
type Result<T> = {
  /** The value that was chosen. */
  selected: T;
};

const pitch = 47, pane = 96, rail = 64, axis = pane + rail / 2, row = (i: number) => (i + 1.5) * pitch;

export default class Switch<T> {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M2 4h10M2 14h4M12 4v10M12 9h4"/><circle cx="6" cy="14" r="1.3"/>
    </svg>`,
    accent: "#c5acff",
    name: "Switch",
    description: "Pass on one of several values, by its number or the first that is not empty",
    tags: ["if", "condition", "branch", "select", "choice", "index", "coalesce", "fallback", "choose", "multiplexer", "mux", "seed"],
  };
  chosen = "";

  execute({ index, case: cases }: Row<T>): Result<T> | undefined {
    const manual = rowKeys("case").indexOf(this.chosen);
    const value = cases[selected(cases, index, manual)];
    if (value !== undefined) return { selected: value };
  }

  display({ index, case: values = [] }: Partial<Row<T>>, output?: Result<T>) {
    const { selected: result } = output ?? {};
    const count = values.length, height = pitch * (count + 1), tap = row((count - 1) / 2);
    const keys = rowKeys("case"), manual = keys.indexOf(this.chosen);
    const position = selected(values, index, manual), locked = plugged("index"), auto = !locked && manual < 0;
    const slider = canvas(2 * pane + rail, height, p => {
      const box = (value: unknown, x: number, y: number) => {
        p.rect(x, y - 17, pane, 34, "glass");
        reading(p, value, x + 8, y, pane - 16, 26, 16);
      };
      box(locked ? index == null ? null : Number(index) : position < 0 ? null : position, 0, pitch / 2);
      box(result, pane + rail, tap);
      p.show("Auto", pane + 7, 6, rail - 14, 30, { fill: auto ? "down" : "key", onPress: !locked && { chosen: "" } });
      p.path([[axis, tap], [pane + rail, tap]], { stroke: "steel", width: 4 });
      p.rect(axis - 4, pitch - 4, 8, row(count - 1) - pitch + 8, "hole");
      values.forEach((value, i) => {
        const y = row(i);
        box(value, 0, y);
        if (position === i) p.rect(9, y + 12, pane - 18, 1.5, "hand");
        p.path([[pane, y], [pane + 10, y]], { stroke: "steel", width: 3 });
        p.circle(pane + 10, y, 4.5, "brass");
        if (!locked) p.rect(0, y - pitch / 2, pane, pitch, { onPress: { chosen: keys[i] } });
      });
      const y = Math.min(row(count - 1), travel("contact", position < 0 ? pitch : row(position)));
      if (y > pitch) p.path([[pane + 10, y], [axis, y]], { stroke: "steel", width: 8 });
      const free = loose("index");
      if (free < 1) p.circle(axis, y, 4, { fill: "cable", stroke: "#101415", opacity: 1 - free });
      p.rect(axis - 12, y - 10, 24, 20, { fill: auto ? "steel" : "brass", radius: 5, lift: 1, opacity: free });
      for (const offset of [-4, 0, 4]) p.rect(axis - 7, y + offset, 14, 1.2, { fill: "quiet", opacity: free });
      if (!locked) p.rect(pane, 36, rail, height - 36, { cursor: "ns-resize", onDrag: ({ y }) => ({
        chosen: y < pitch ? "" : keys[Math.min(count, Math.floor(y / pitch)) - 1],
      }) });
    }).ports({ input: "index", at: pitch / 2 / height }).ports({ output: "selected", at: tap / height }).ports({ input: "case", at: 1 });
    values.forEach((_, i) => slider.ports({ input: "case" + i, label: String(i), at: row(i) / height }));
    return plate(slider);
  }
}
