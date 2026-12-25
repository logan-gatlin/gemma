import { numbersOf } from "./moved.js";

export function climbs(ids, count = ids.length) {
  for (let i = 1; i < count; i++) if (!(ids[i] > ids[i - 1])) return false;
  return true;
}

export function namesOf(places, seats) {
  const own = places.points?.id === "number" && numbersOf(places, "id");
  return own && (climbs(own) || new Set(own).size === own.length) ? own : Float64Array.from(seats ?? { length: places.length }, (seat, i) => seat ?? i);
}

export function paired(ids, old, count = old.length) {
  const from = new Float32Array(new SharedArrayBuffer(4 * ids.length)), gone = [];
  if (climbs(ids) && climbs(old, count)) {
    let row = 0;
    for (let i = 0; i < ids.length; i++) {
      while (row < count && old[row] < ids[i]) gone.push(row++);
      from[i] = row < count && old[row] === ids[i] ? row++ : -1;
    }
    while (row < count) gone.push(row++);
  } else {
    const known = new Map();
    for (let row = 0; row < count; row++) known.set(old[row], row);
    ids.forEach((own, i) => {
      from[i] = known.get(own) ?? -1;
      known.delete(own);
    });
    for (const row of known.values()) gone.push(row);
  }
  return { from, gone };
}
