import { any, array, equalValues, input, instruments, node, number, output, ui, type Good, type Kind } from "@gemma/core";
import { itemOf } from "@gemma/core/internal.ts";
import { along, bed, cover, middle, row, tall, width } from "./belt.ts";
import { example } from "./lists.ts";

const height = 116, slot = 90;

type List = readonly unknown[] | null;
function find(list: List, value: unknown) {
  if (!list || value === null) return null;
  const at = typeof value === "object" ? list.findIndex(item => equalValues(item, value)) : list.indexOf(value);
  return at < 0 ? null : at;
}

function face(list: readonly unknown[], kind: Kind, value: unknown, position: number | null, preview = false) {
  const { mint, amber, low, dim, tray } = instruments, count = list.length, found = position !== null;
  const wide = instruments.chipWidth(value === null ? list : [value], kind), pitch = Math.max(wide, instruments.chipWidth(list, kind)) + 6, seats = along(count, pitch, position);
  const chips: Good[] = seats.map(({ i, x }) => ({ value: list[i], x, y: row, width: pitch - 6, height: 27, opacity: value === null || i === position ? 1 : 0.5 }));
  if (value !== null) chips.push({ value, x: middle, y: slot, width: 72, height: 30, lift: 2, opacity: preview ? 0.4 : 1 });
  return tray(width, height, chips, kind, p => {
    bed(p, 0);
    p.trace(`M0 ${slot}H${middle - 36}`, value === null ? low : preview ? dim : amber, 2.4);
    if (found) p.path(`M${middle} ${slot - 15}V${tall - 4}`, preview ? dim : mint, 2);
    if (value === null) p.draw.rect(middle - 36, slot - 15, 72, 30, { radius: 3, stroke: "#8b969a", strokeWidth: 1.4 });
    p.well(width - 56, slot - 15, 56, 30);
    p.text(found ? String(position) : "—", width - 28, slot + 6, found && !preview ? mint : dim, 16, "middle", 48);
  }, p => cover(p, 0, seats, { count, pitch, place: position, color: mint, preview }));
}

export default node({
  name: "Find", accent: "#8fc7ff",
  description: "Tell at which index a list has a value",
  tags: ["search", "position", "where", "contains", "includes", "lookup", "match", "array", "list", "index"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="7.6" cy="7.6" r="5.2"/><path d="M11.6 11.6l4.4 4.4M7.6 5.4v4.4M6.4 6.2l1.2-.8"/>
  </svg>`,
  inputs: {
    list: input(array(any()), null, "The list to search."),
    value: input(any(), null, "The value to look for."),
  },
  outputs: { index: output(number(), "Where the value first appears, counted from 0.") },
  execute: ({ inputs: { list, value } }) => ({ index: find(list, value) }),
  display({ ports, outputs }) {
    const { list, value } = ports, preview = !list.connected && !value.connected;
    const panel = preview ? face(example, number(), example[1], 1, true) : face(list.value ?? [], itemOf(list.shape), value.value, outputs.index);
    return [instruments.mount(ui.fixed(width, height, panel), { list: row, value: slot }, { index: slot })];
  },
});
