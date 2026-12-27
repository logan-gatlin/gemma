import { typeOf, type Vector2 } from "@gemma/core";
import { canvas, field, knob, moved, row } from "@gemma/ui";

export function dial(name: string, value: number | null, span: Vector2, step: number, width = 212) {
  const turn = typeOf(name) ? knob(name) : canvas(82, 82, p => p.show(value, 0, 0, 82, 82, {
    fill: "knob", span, cursor: "ns-resize", onDrag: { [name]: ({ dy }) => dy ? moved(value ?? 0, -dy, step, { min: 0 }) : value },
  }));
  return row(turn, field(name, { label: "", min: 0, step }).width(width - 89).height(43).fontSize(22));
}
