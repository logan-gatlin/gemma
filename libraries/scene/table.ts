import { instruments, type Tools, type Vector2 } from "@gemma/core";

export function tag(p: Tools, [x, y]: Vector2, width: number, value: number | null, { ink, locked, size = 12, digits = 4, unit }: { readonly ink: string; readonly locked?: boolean; readonly size?: number; readonly digits?: number; readonly unit?: string }) {
  p.draw.rect(x - width / 2, y - 9, width, 18, { radius: 3, fill: locked ? "#101c20" : "#fffdf2", stroke: locked ? "#0c1517" : ink });
  p.number(value, { x: x - width / 2 + 2, y, width: width - 4, align: "middle", size, digits, unit, color: locked ? instruments.mint : ink });
}
