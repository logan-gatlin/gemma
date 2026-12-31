import { gp, type Numbers } from "@gemma/core";
import { canvas, moved } from "@gemma/ui";
import { typeOf } from "@gemma/core/internal.ts";
import { positionOf } from "./elements.ts";
import { perlin } from "./perlin.ts";

const width = 212, height = 92, middle = width / 2, unit = 48, pitch = 2;
const top = 16, bottom = height - 16;
const y = (level: number) => gp.round(bottom - (bottom - top) * level);

interface Look { readonly size: number; readonly detail: number; readonly seed: number }

export const smallest = 0.001;
export const startOf = (place: unknown) => place !== null && typeof place === "object" ? 200 : 1;
export const level = (place: Numbers, { size, detail, seed }: Look) =>
  perlin(place.map(n => n / size), detail, Math.floor(seed));

export function terrain(place: unknown, value: number | null, start: number, { size, detail, seed }: Partial<Look>) {
  const [at = 0, ...rest] = positionOf(place) ?? [], locked = !!typeOf("place"), needle = locked ? "cable" : "fault";
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, locked ? "glass" : "paper");
    for (let x = middle - at / start % 1 * unit - 4 * unit; x < width - 4; x += unit / 4) {
      if (x > 4) for (const row of [9, height - 9]) p.circle(x, row, 2, "#0e171b");
    }
    p.path(`M3 ${top}H${width - 3}M3 ${bottom}H${width - 3}`, { stroke: "faint", opacity: 0.5 });
    if (value === null || size === undefined || detail === undefined || seed === undefined) return void p.show(null, 0, 0, width, height);
    const line = gp.trail(Array.from({ length: (width - 8) / pitch + 1 }, (_, i) => {
      const x = 4 + i * pitch;
      return [x, y(x === middle ? value : level([at + (x - middle) * start / unit, ...rest], { size, detail, seed }))] as const;
    }));
    p.path(line + `L${width - 4} ${bottom}L4 ${bottom}Z`, { fill: "cable", opacity: 0.16 });
    p.path(line, { stroke: "cable", width: 2.2 });
    p.path([[middle, 4], [middle, height - 4]], { stroke: needle, width: 1.4 });
    p.circle(middle, y(value), 4.8, { fill: needle, stroke: "#172322" });
  }).onDrag({ place: ({ dx }) => dx ? moved(at, -dx, start / unit) : place }).cursor("grab").ports({ input: "place", output: "value" });
}
