import { any, array, equalValues, instruments, itemOf, number, one, ui } from "@gemma/core";
import { example } from "./lists.js";

const width = 212, height = 116, middle = width / 2, belt = 62, row = 24, slot = 90;

function find(list, value) {
  if (!list || value === null) return null;
  const at = typeof value === "object" ? list.findIndex(item => equalValues(item, value)) : list.indexOf(value);
  return at < 0 ? null : at;
}

function face(list, kind, value, position, preview) {
  const { mint, amber, low, dim, tray, travel } = instruments, count = list?.length ?? 0;
  const wide = instruments.chipWidth(value === null ? list : [value], kind), pitch = Math.max(wide, instruments.chipWidth(list, kind)) + 6;
  const roll = travel("roll", position ?? 0), found = position !== null, reach = 0.5 * width / pitch + 0.6, chips = [], numbers = [];
  for (let i = Math.max(0, Math.ceil(roll - reach)); i <= Math.min(count - 1, roll + reach); i++) {
    const x = middle + (i - roll) * pitch;
    chips.push({ value: list[i], x, y: row, width: pitch - 6, height: 27, opacity: value === null || i === position ? 1 : 0.5 });
    numbers.push([x, i]);
  }
  if (value !== null) chips.push({ value, x: middle, y: slot, width: 72, height: 30, lift: 2, opacity: preview ? 0.4 : 1 });
  const side = pitch / 2 + 1;
  return tray(width, height, chips, kind, p => {
    p.opening(0, 0, width, belt, { fill: "#222c30" });
    p.trace(`M0 ${slot}H${middle - 36}`, value === null ? low : preview ? dim : amber, 2.4);
    if (found) p.path(`M${middle} ${slot - 15}V${belt - 4}`, preview ? dim : mint, 2);
    if (value === null) p.draw.rect(middle - 36, slot - 15, 72, 30, { radius: 3, stroke: "#8b969a", strokeWidth: 1.4 });
    p.well(width - 56, slot - 15, 56, 30);
    p.text(width - 28, slot + 6, found ? String(position) : "—", found && !preview ? mint : dim, 16, "middle", 48);
  }, p => {
    if (preview) p.veil({ height: belt });
    p.lip(0, 0, width, belt, { ends: 16 });
    for (const [x, i] of numbers) if (x > 12 && x < width - 12) p.text(x, 54, String(i), i === position ? mint : low, 10);
    p.note(!count && "—", { y: row });
    if (found) p.path(`M${middle - side} ${row - 9}v-6.5h7m${2 * side - 14} 0h7v6.5M${middle - side} ${row + 9}v6.5h7m${2 * side - 14} 0h7v-6.5`, mint, 2);
  });
}

export default {
  name: "Find", accent: "#8fc7ff",
  description: "Tell at which index a list has a value",
  tags: ["position", "search", "where", "contains", "includes", "lookup", "match", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="7.6" cy="7.6" r="5.2"/><path d="M11.6 11.6l4.4 4.4M7.6 5.4v4.4M6.4 6.2l1.2-.8"/>
  </svg>`,
  inputs: {
    list: [array(any()), "The list to search."],
    value: [one(), "The value to look for."],
  },
  outputs: { index: [number(), "Where the value first appears, counted from 0."] },
  execute: ({ inputs: { list, value } }) => ({ index: find(list, value) }),
  display({ ports, output }) {
    const { list, value } = ports, preview = !list.connected && !value.connected;
    const panel = preview ? face(example, number(), example[1], 1, true) : face(list.value, itemOf(list.shape), value.value, output("index"));
    return [instruments.mount(ui.fixed(width, height, panel), { list: row, value: slot }, { index: slot })];
  },
};
