import { instruments, ui, type Kind } from "@gemma/core";

const width = 168, height = 76, display = 34, y = display / 2;

export function radio(way: "transmits" | "receives", value: unknown, shape?: Kind) {
  const panel = ui.fixed(width, height, instruments.face(width, height, p => {
    p.well(0, 0, width, display);
    p.value(value, { x: 10, y, width: width - 20, size: 18, shape });
  }).child(ui.sign(way, { top: display + 8 })));
  return [way === "transmits" ? instruments.mount(panel, { value: y }) : instruments.mount(panel, {}, { value: y })];
}
