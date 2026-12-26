import { any, array, input, instruments, node, number, output, ui, withGaps, type Kind, typeOf } from "@gemma/core";
import { itemOf, lengthOf } from "@gemma/core/internal.ts";
import { cord, cordColors, example } from "./lists.ts";

const width = 212, height = 112, edge = 8, few = 6, rows = { list: 21, previous: 91 };

const shifted = (list: readonly unknown[]) => list.length ? withGaps([null, ...list.slice(0, -1)]) : [];

function face(list: readonly unknown[], kind: Kind, preview = false) {
  const { chipWidth, low, tray } = instruments, count = list.length, whole = count <= few;
  const room = width - 2 * edge - (whole ? 0 : 12), shown = whole ? count : Math.round(room / (chipWidth(list, kind) + 4));
  const pitch = Math.min(66, room / Math.max(shown, 1)), left = whole ? (width - count * pitch) / 2 : edge;
  const place = (i: number) => left + (i + 0.5) * pitch, card = { width: pitch - 4, height: 27 };
  const labels = Array.from({ length: shown }, (_, i) => [
    { value: list[i], x: place(i), y: rows.list, ...card },
    { value: i ? list[i - 1] : null, x: place(i), y: rows.previous, ...card },
  ]).flat();
  return tray(width, height, labels, kind, p => {
    p.opening(0, 0, width, height, { fill: "#232d31" });
    if (!count) return p.note("—");
    const cords = Array.from({ length: shown }, (_, i) => cord(place(i), i === count - 1 ? width + 20 : place(i + 1), 38, 74));
    p.path(cords.join(""), "#00000070", 5.4);
    cords.forEach((line, i) => p.path(line, cordColors[i % cordColors.length], 3.4));
    if (!whole) for (const y of [rows.list, rows.previous]) p.text("…", place(shown) - pitch / 2 + 2, y + 3, low, 13, "start");
  }, p => {
    if (preview) p.veil();
    p.lip(0, 0, width, height);
  });
}

export default node({
  name: "Previous Item", accent: "#8fc7ff",
  description: "Give each item of a list the one before it",
  tags: ["before", "last", "neighbor", "shift", "offset", "pairs", "difference", "delta", "connect points", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 9.2h5v5.4h-5z" fill="currentColor"/><path d="M11.2 9.2h5v5.4h-5zM4.3 6C5.4 2.6 11 2.2 13.2 5.4M13.6 2.6v3.2h-3.2"/>
  </svg>`,
  inputs: { list: input(array(any()), null, "The list whose neighbors you want.") },
  outputs: () => ({ previous: output(array(itemOf(typeOf("list")), lengthOf(typeOf("list"))), "For each item, the one before it.") }),
  execute: ({ inputs: { list } }) => list && { previous: shifted(list) },
  display({ ports: { list } }) {
    const panel = list.connected ? face(list.value ?? [], itemOf(list.shape)) : face(example, number(), true);
    return [instruments.mount(ui.fixed(width, height, panel), { list: rows.list }, { previous: rows.previous })];
  },
});
