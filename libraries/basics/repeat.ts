import { type Kind, type Range, type Step } from "@gemma/core";
import { atMost, clamp, itemOf, plugged, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { chip, chipWidth, example } from "./lists.ts";

const maxItems = 16 * 1024 * 1024;
const bounds = { min: 0, max: 0xffffffff };
const countOf = (copies: number) => clamp(Math.floor(copies), bounds.min, bounds.max);
const width = 212, height = 94, slit = 201, edge = 6, room = slit - edge - 9, gap = 2, apart = 6, rows = { list: 20, tape: 70 };

type Row<T> = {
  /** The list whose items are repeated. */
  list: readonly (T | null)[] | null;
  /** How many times each item appears. */
  count: Range<0, 4294967295> & Step<1> | null;
};

type Result<T> = {
  /** The list with every item repeated. */
  repeated: readonly (T | null)[] | null;
};

export default class Repeat<T> {
  static meta = {
    name: "Repeat",
    description: "Repeat each item of a list",
    tags: ["array", "vector", "copy", "duplicate", "samples"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7">
      <path d="M6.85 6.85H3q-1.15 0-1.15 1.15v7q0 1.15 1.15 1.15h7q1.15 0 1.15-1.15v-3.85"/>
      <rect x="6.85" y="1.85" width="9.3" height="9.3" rx="1.15"/>
    </svg>`,
    accent: "#55d9c1",
  };
  count: Range<0, 4294967295> & Step<1> = 2;

  execute(given: readonly Row<T>[]): Result<T>[] {
    return given.map(({ list, count }) => {
      if (list === null || count === null) return { repeated: null };
      const copies = countOf(count);
      if (copies === 1) return { repeated: list };
      atMost(list.length * copies, maxItems, "items");
      const repeated = new Array<T | null>(list.length * copies);
      for (let i = 0; i < list.length; ++i)
        repeated.fill(list[i], i * copies, (i + 1) * copies);
      return { repeated };
    });
  }

  display({ list, count }: Row<T>) {
    const error = list && count !== null && list.length * countOf(count) > maxItems;
    const kind = itemOf(typeOf<Kind>("list")), preview = !plugged("list") && list === null;
    const values = preview ? example : list, opacity = preview ? 0.48 : 1;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, error ? height : 2 * rows.list, "glass");
      if (error) return p.show(null, 0, 0, width, height);
      p.rect(slit - 2, 46, 14, 48, "hole");
      p.rect(3, 53, slit, 33, { fill: ["#f3dfa6", "#e6cb84"], lift: 1 });
      p.rect(slit - 5, 47, 9, 46, { fill: "steel", radius: 2, lift: 1 });
      for (const y of [51, 89]) p.circle(slit - 0.5, y, 2.5, "screw");
      if (!values?.length || count === null) return p.show(null, 0, 0, width, 40);
      const copies = countOf(count), places = Math.max(1, copies), n = values.length;
      const fitted = (room - (n - 1) * apart - n * (places - 1) * gap) / (n * places);
      const widthOf = chipWidth(kind, values[0]), card = fitted < 18 ? widthOf : Math.min(widthOf, fitted);
      const used = n * (places * (card + gap) - gap) + (n - 1) * apart;
      const more = used > room + 0.01, end = edge + room - (more ? 14 : 0);
      let x = edge + Math.max(0, (room - used) / 2);
      for (const value of values) {
        const shown = Math.min(places, Math.floor((end - x + gap + 0.01) / (card + gap)));
        if (shown < 1) break;
        const last = x + shown * (card + gap) - gap;
        const label = typeof value === "number" && card < 24 && !Number.isInteger(value) && Math.abs(value) < 1000 && Math.abs(value) >= 0.001
          ? String(Number(value.toPrecision(3))).replace(/^(-?)0\./, "$1.") : null;
        const stamp = (x: number, y: number, w: number, h: number) => {
          if (!label) return chip(p, value, x, y, w, h, kind, opacity);
          const size = Math.min(12, (w - 2) / (label.length * 0.58 - (label.includes(".") ? 0.24 : 0)));
          p.show(label, x - w / 2, y - h / 2, w, h, { size, fill: ["#fffef9", "#efede4"], radius: 3, lift: 1, opacity });
        };
        stamp((x + last) / 2, rows.list - 2, label ? Math.min(widthOf, last - x) : card, 23);
        for (let k = 0; copies && k < shown; k++) stamp(x + k * (card + gap) + card / 2, rows.tape, card, 26);
        if (copies) p.path(`M${x + 1} 32v3H${last - 1}` + (shown < copies ? "" : "v-3"), { stroke: "cable", opacity: 0.65 });
        x = last + apart;
      }
      if (more) p.show("…", width - 24, rows.list - 10, 16, 20, { size: 13 });
      if (more && copies) p.show("…", slit - 23, rows.tape - 10, 16, 20, { size: 13 });
    }).ports({ input: "list", at: rows.list / height }).ports({ output: "repeated", at: rows.tape / height });
    return plate(panel, field("count"));
  }
}
