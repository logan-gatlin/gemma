import type { Kind, Several } from "@gemma/core";
import { isList, itemOf, lengthOf, received, typeOf } from "@gemma/core/internal.ts";
import { canvas, plate, type Pen } from "@gemma/ui";
import { chip, chipWidth, jackets } from "./lists.ts";

type List<T> = readonly (T | null)[];
type Row<T> = {
  /** A list to join on, in order from the top. */
  list: Several<List<T> | List<List<T>> | null>;
};
type Result<T> = {
  /** The items of all lists in one list. */
  chain: List<T> | null;
};

const width = 212, pitch = 47, strip = 46;
const flat = (shape?: Kind) => isList(itemOf(shape)) ? itemOf(itemOf(shape)) : itemOf(shape);
const reach = (shape?: Kind) => isList(itemOf(shape)) ? undefined : lengthOf(shape);
const rows = (): readonly (Kind | undefined)[] => Object.values(typeOf("list") ?? {});
function laid<T>(list: List<T | List<T>> | null | undefined, shape?: Kind): List<T> | null {
  const size = reach(shape);
  if (!list) return size === undefined ? null : Array<null>(size).fill(null);
  return isList(itemOf(shape)) ? list.flatMap<T | null>(items => items ?? []) : list as List<T>;
}

function wagon(p: Pen, list: readonly unknown[], kind: Kind, i: number, x: number, y: number, room: number, wide: number, count: boolean) {
  const color = jackets[i % jackets.length], text = String(list.length), tail = count ? 11 + 7 * text.length : 0;
  p.rect(x, y - 16, room, 32, { fill: "hole", radius: 4 });
  p.rect(x + 2, y + 14, Math.max(0, room - 4), 2, { fill: color, radius: 1 });
  if (count) p.show(text, x + room - tail, y - 11, tail - 6, 22, { align: "end", size: 12 });
  if (wide < 16) {
    if (room > 7 * text.length + 4) p.show(text, x, y - 11, room, 22, { size: 12 });
    return;
  }
  const space = room - tail - 5, more = list.length * (wide + 4) > space + 1;
  const shown = Math.floor((space + 1 - (more ? 12 : 0)) / (wide + 4));
  list.slice(0, Math.max(0, shown)).forEach((value, j) => chip(p, value, x + 5 + wide / 2 + j * (wide + 4), y, wide, 22, kind));
  if (more) p.show("…", x + space - 9, y - 10, 13, 20, { size: 12 });
}

export default class Chain<T> {
  static meta = {
    name: "Chain",
    accent: "#8fc7ff",
    description: "Put lists end to end in one list",
    tags: ["join", "combine", "concatenate", "append", "merge", "extend", "flatten", "union", "array", "list", "prepend"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 5.5h5.4v7H1.8zM10.8 5.5h5.4v7h-5.4zM7.2 9h3.6"/>
    </svg>`,
  };

  execute(given: readonly Row<T>[]): Result<T>[] {
    const types = rows();
    return given.map(({ list }) => {
      const chain: (T | null)[] = [];
      let found = false;
      for (const [i, items] of list.entries()) {
        const values = laid(items, types[i]);
        if (!values) continue;
        for (const value of values) chain.push(value);
        found = true;
      }
      return { chain: found ? received("chain", chain) : null };
    });
  }

  display({ list }: Row<T>) {
    const types = rows(), inputs = list.map((items, i) => {
      const values = laid(items, types[i]), kind = flat(types[i]);
      return { values, kind, i, wide: chipWidth(kind, values?.[0]) };
    });
    const height = Math.max(1, inputs.length) * pitch + strip, end = height - strip / 2;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      inputs.forEach(({ values, kind, i, wide }) => {
        const y = (i + 0.5) * pitch;
        if (values) wagon(p, values, kind, i, 8, y, width - 16, wide, true);
        else p.show(null, 0, y - 14, width, 28);
      });
      const cars = inputs.flatMap(input => input.values?.length ? [{ ...input, values: input.values }] : []);
      const total = cars.reduce((n, car) => n + car.values.length, 0), gap = Math.min(6, 60 / cars.length);
      p.path([[6, end], [width - 6, end]], { stroke: "brass", width: 3 });
      if (!total) return p.show(null, 0, end - 22, width, 16);
      const room = width - 16 - (cars.length - 1) * gap, least = Math.min(18, room / cars.length);
      const wide = Math.min(52, (room - cars.length * 6) / total - 4);
      let x = 8;
      for (const { values, kind, i } of cars) {
        const w = wide >= 16 ? values.length * (wide + 4) + 6 : least + (room - least * cars.length) * values.length / total;
        wagon(p, values, kind, i, x, end, w, wide, false);
        x += w + gap;
      }
    }).ports({ output: "chain", at: end / height }).ports({ input: "list", at: end / height });
    inputs.forEach(({ i }) => panel.ports({ input: "list" + i, at: (i + 0.5) * pitch / height }));
    return plate(panel);
  }
}
