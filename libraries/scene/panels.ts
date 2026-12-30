import type { Button } from "@gemma/motion/transport.ts";
import { gp, type Size, type Vector2 } from "@gemma/core";
import { canvas, readout } from "@gemma/ui";
import { plugged, plural, resetKey } from "@gemma/core/internal.ts";
import { geometryOf, recipeOf, type Geometry } from "./copies.ts";
import { hasSplats } from "./dots.ts";
import { isTable, withoutGaps } from "./places.ts";
import { program } from "./pushes.ts";
import type { View } from "./view.ts";
import type { Force, Light, Wired } from "./shapes.ts";

export type Mounted = ReturnType<typeof mount>;
interface Room extends Size { readonly x?: number; readonly y?: number; readonly margin?: number }
export const present = (value: unknown) => Array.isArray(value) ? value.some(Boolean) : !!value;
export const countsOf = (rows: Wired) => rows.map(things => {
  if (!things || !present(things)) return null;
  const shapes: readonly Geometry[] = isTable(things) ? [things] : things.filter(thing => thing !== null).map(geometryOf);
  const many = shapes.reduce((sum, shape) => sum + (isTable(shape) ? withoutGaps(shape).length : recipeOf(shape)?.count ?? 1), 0);
  return plural(many, !shapes.length || !shapes.every(isTable) ? "object" : shapes.every(hasSplats) ? "splat" : "dot");
});
export const thingRows = (object: Wired, numbered = false) =>
  countsOf(object).map((count, i) => readout(count, { color: "cable" }).ports({ input: "object" + i, ...numbered && { label: object.length > 1 ? "Object " + i : "Object" } }));
export const lightRows = (light: readonly (readonly (Light | null)[] | null | undefined)[], limit = "") =>
  light.map((value, i) => readout(value && present(value) ? plural(value.filter(Boolean).length, "light") + limit : null, { color: "cable" }).ports({ input: "light" + i }));

export const forceRows = (force: readonly (readonly (Force | null)[] | null | undefined)[]) => force.map((forces, i) => {
  const title = forces?.filter(force => force !== null).map(({ push }) => program(push).title ?? "Force").join(" · ");
  return readout(title || null, { color: "cable" }).ports({ input: "force" + i });
});

export const resetRow = (width: number, button: Button, reset?: boolean | null) =>
  (plugged("reset") ? readout(reset) : canvas(width, 34, p => p.show("↺", 0, 0, width, 34, { ...resetKey(button.down), onDrag: ({ held }) => button.press(held) }))).ports({ input: "reset" });

export function mount(camera: Pick<View, "frame">, { x = 0, y = 0, width, height, margin = 12 }: Room) {
  const { scale, box: [left, top, w, h] } = gp.fit(camera.frame, { x, y, width, height }, margin);
  return {
    left, top, w, h, scale,
    at: ([px, py]: Vector2): Vector2 => [left + px * scale, top + py * scale],
    from: ([gx, gy]: Vector2): Vector2 => [(gx - left) / scale, (gy - top) / scale],
  };
}
