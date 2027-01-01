import { type Vector2 } from "@gemma/core";
import { controlling, plugged } from "@gemma/core/internal.ts";
import { canvas, field, moved, row } from "@gemma/ui";

export function dial(name: string, value: number | null, span: Vector2, step: number, width = 212) {
  const turn = canvas(82, 82, p => p.show(value, 0, 0, 82, 82, plugged(name) ? { type: name, fill: "knob" } : {
    fill: "knob", span, cursor: "ns-resize", onDrag: controlling(name, ({ dy }) => ({ [name]: dy ? moved(value ?? 0, -dy, step, { min: 0 }) : value })),
  }));
  return row(turn, field(name, { min: 0, step }).width(width - 89).height(43).fontSize(22));
}
