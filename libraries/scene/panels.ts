import { gp, instruments, ui, type Port, type Size, type Vector2 } from "@gemma/core";
import { readout } from "@gemma/ui";
import { plural } from "@gemma/core/internal.ts";
import { geometryOf, recipeOf, type Geometry } from "./copies.ts";
import { isTable, withoutGaps } from "./places.ts";
import { program } from "./pushes.ts";
import type { View } from "./view.ts";
import type { Force, Wired } from "./shapes.ts";

export type Mounted = ReturnType<typeof mount>;
interface Room extends Size { readonly x?: number; readonly y?: number; readonly margin?: number }
export const countsOf = (rows: Wired) => rows.map(things => {
  if (!things) return null;
  const shapes: readonly Geometry[] = isTable(things) ? [things] : things.filter(thing => thing !== null).map(geometryOf);
  const many = shapes.reduce((sum, shape) => sum + (isTable(shape) ? withoutGaps(shape).length : recipeOf(shape)?.count ?? 1), 0);
  return plural(many, shapes.length && shapes.every(isTable) ? "dot" : "object");
});
export const thingRows = (object: Readonly<Record<string, Wired[number]>>, counts?: readonly (string | null)[] | null) =>
  Object.entries(object).map(([input, value], i) => readout(value && counts?.[i], { color: "cable" }).ports({ input }));

const titled = (forces: readonly (Force | null)[] | null) => forces?.filter(force => force !== null).map(({ push }) => program(push).title ?? "Force").join(" · ") || null;
export const forceRows = (rows: readonly Port<readonly (Force | null)[]>[], alone: string | null = null) => ui.column([
  ...rows.map(({ name, value }) => ui.ports(ui.readout(titled(value)), { input: name })),
  rows.length || !alone ? instruments.addInput("force") : ui.ports(ui.readout(alone), { input: "force" }),
]);

export function mount(camera: Pick<View, "frame">, { x = 0, y = 0, width, height, margin = 12 }: Room) {
  const { scale, box: [left, top, w, h] } = gp.fit(camera.frame, { x, y, width, height }, margin);
  return {
    left, top, w, h, scale,
    at: ([px, py]: Vector2): Vector2 => [left + px * scale, top + py * scale],
    from: ([gx, gy]: Vector2): Vector2 => [(gx - left) / scale, (gy - top) / scale],
  };
}
