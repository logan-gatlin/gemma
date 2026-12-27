import type { Numbers } from "@gemma/core";
import { about, isColumn } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { isTable } from "./places.ts";
import type { Seats } from "./laid.ts";

type Ids = ArrayLike<number>;
export function climbs(ids: Ids, count = ids.length) {
  for (let i = 1; i < count; i++) if (!(ids[i] > ids[i - 1])) return false;
  return true;
}

export function namesOf(places: Seats, seats?: Numbers | null) {
  const column = isTable(places) && about(places).points.id?.type === "number" ? columnOf(places, "id") : null, own = isColumn(column) ? column.read() : column;
  return own && (climbs(own) || new Set<number>(own).size === own.length) ? own : Float64Array.from(seats ?? { length: places.length }, (seat: number | undefined, i) => seat ?? i);
}

export function paired(ids: Ids, old: Ids, count = old.length) {
  const from = new Float32Array(new SharedArrayBuffer(4 * ids.length)), gone: number[] = [];
  if (climbs(ids) && climbs(old, count)) {
    let row = 0;
    for (let i = 0; i < ids.length; i++) {
      while (row < count && old[row] < ids[i]) gone.push(row++);
      from[i] = row < count && old[row] === ids[i] ? row++ : -1;
    }
    while (row < count) gone.push(row++);
  } else {
    const known = new Map<number, number>();
    for (let row = 0; row < count; row++) known.set(old[row], row);
    for (let i = 0; i < ids.length; i++) {
      from[i] = known.get(ids[i]) ?? -1;
      known.delete(ids[i]);
    }
    for (const row of known.values()) gone.push(row);
  }
  return { from, gone };
}
