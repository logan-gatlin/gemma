import { any, array, input, instruments, node, number, output, ui, type Kind, type Numbers, typeOf, union } from "@gemma/core";
import { itemOf } from "@gemma/core/internal.ts";
import { along, bed, cover, middle, row, tall, width } from "./belt.ts";
import { example } from "./lists.ts";

const top = 50, height = top + tall, low = top + row, high = 23;
type List = readonly unknown[] | null;
const vector = { type: "vector", items: number() } as Kind<Numbers>;
const pitchOf = (list: List, kind: Kind) => instruments.chipWidth(list, kind) + 6;
const at = (list: List, position: number | null) => list && position !== null ? list[Math.floor(position)] ?? null : null;

function face(list: readonly unknown[], kind: Kind, position: number | null, taken: ReadonlySet<number>, result: unknown, driven: boolean, preview: boolean) {
  const { mint, amber, dim, tray } = instruments, count = list.length, pitch = pitchOf(list, kind), chip = pitch - 6;
  const place = position === null ? null : Math.max(-1, Math.min(count, Math.floor(position))), seats = along(count, pitch, place);
  const shown = seats.map(({ i, x, far }) => {
    const near = place === null ? 0 : Math.max(0, 1 - far), up = near * near * (3 - 2 * near);
    return { value: list[i], x, y: low + (high - low) * up, width: chip + (88 - chip) * up, height: 27 + 9 * up, lift: 1 + 2 * up, opacity: preview ? 1 - 0.6 * up : 1 };
  }).sort((a, b) => a.width - b.width);
  return tray(width, height, shown, kind, p => {
    bed(p, top);
    if (count) p.draw.rect(middle - chip / 2 - 1, low - 14.5, chip + 2, 29, { radius: 4, fill: "#0b1113" });
    if (result !== null) p.trace(`M${middle + 40} ${high}H${width}`, preview ? dim : mint, 2.4);
    else p.draw.rect(middle - 44, high - 18, 88, 36, { radius: 3, stroke: "#8b969a", strokeWidth: 1.4 });
  }, p => cover(p, top, seats, { count, pitch, place, color: driven ? mint : amber, taken, preview }));
}

export default node({
  name: "Item", accent: "#8fc7ff",
  description: "Take one item out of a list by its index",
  tags: ["element", "position", "pick", "select", "get", "nth", "lookup", "slice", "reorder", "choose", "shuffle", "blue", "array", "list", "red", "green", "rgb", "channel", "separate xyz", "first", "last", "index"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 11h3.6v4.6H1.8zM12.6 11h3.6v4.6h-3.6z"/><path d="M6.6 2.4h4.8v5.4H6.6z" fill="currentColor"/>
  </svg>`,
  types: {} as { data: { roll: { pitch: number } } },
  inputs: {
    list: input(union(vector, array(any())), null, "The list to take from."),
    index: input(number({ step: 1 }), 0, "Which item to take, counted from 0."),
  },
  outputs: () => ({ item: output(itemOf(typeOf("list")), "The item at that index.") }),
  execute: ({ inputs: { list, index } }) => ({ item: at(list, index) }),
  actions: {
    roll({ start, connected, data: { pitch }, dx }) {
      const list = connected.includes("list") ? start.list : example;
      return !dx || !list?.length || start.index === null ? {} : { index: Math.max(0, Math.min(list.length - 1, Math.round(start.index - dx / pitch))) };
    },
  },
  display(context) {
    const { list, index } = context.ports, value = instruments.sample(context, "index"), free = !index.connected;
    const taken = new Set((free ? [value] : index.all).filter(n => n !== null).map(Math.floor));
    const [values, kind, item] = list.connected ? [list.value ?? [], itemOf(list.shape), context.outputs.item] : [example, number(), at(example, value)];
    const belt = face(values, kind, value, taken, item, !free, !list.connected);
    if (values.length > 1) belt.cursor("ew-resize").onDrag(free && ui.action("roll", { pitch: pitchOf(values, kind) }), { follows: true });
    return [
      instruments.mount(ui.fixed(width, height, belt), { list: low }, { item: high }),
      ui.number("index"),
    ];
  },
});
