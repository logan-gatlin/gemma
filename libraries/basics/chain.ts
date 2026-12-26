import { any, array, gp, instruments, node, output, ui, union, withGaps, type Align, type Good, type Kind, type Tools, input, optional, typeOf } from "@gemma/core";
import { inWords, isList, itemOf, lengthOf } from "@gemma/core/internal.ts";
import { common, jackets } from "./lists.ts";

const width = 212, pitch = instruments.jack, strip = 46;
const flat = (shape: Kind) => isList(itemOf(shape)) ? itemOf(itemOf(shape)) : itemOf(shape);
const reach = (shape: Kind) => isList(itemOf(shape)) ? undefined : lengthOf(shape);
const rows = (): readonly (Kind | undefined)[] => Object.values(typeOf("list") ?? {});
function laid(list: readonly unknown[] | null | undefined, shape: Kind = any()) {
  const size = reach(shape);
  if (!list) return size === undefined ? null : Array<unknown>(size).fill(null);
  return isList(itemOf(shape)) ? list.flatMap(items => items ?? []) : list;
}

function wagon({ draw }: Tools, x: number, y: number, w: number, h: number, color: string) {
  const rim = Math.min(0.7, w / 4);
  draw.rect(x, y - h / 2, w, h, { radius: 4, fill: "#0b1012", shadow: { y: 1.5, blur: 2, color: "#0b1013a0" } });
  draw.rect(x + rim, y - h / 2 + 0.7, w - 2 * rim, h - 1.4, { radius: 3.4, fill: gp.linear(instruments.tint(color, 0.2), instruments.tint(color, -0.25)) });
}

function goodsOn(list: readonly unknown[], x: number, y: number, room: number, height: number, wide: number) {
  const fits = Math.floor((room + 4) / (wide + 4)), shown = list.length > fits ? Math.max(0, Math.floor((room - 10) / (wide + 4))) : list.length;
  return { shown, labels: list.slice(0, shown).map((value, i) => ({ value, x: x + wide / 2 + i * (wide + 4), y, width: wide, height })) };
}

type Wagon = readonly [x: number, y: number, w: number, h: number, color: string, coupled?: number];
type Note = readonly [x: number, y: number, text: string, color: string, align?: Align];
function face(lists: readonly (readonly unknown[] | null)[], kind: Kind) {
  const chip = instruments.chipWidth(lists.find(list => list?.length), kind) - 2;
  const { tray } = instruments, rows = Math.max(1, lists.length), height = rows * pitch + strip, end = height - strip / 2 + 1;
  const total = lists.reduce((sum, list) => sum + (list?.length ?? 0), 0), ready = lists.some(Boolean);
  const labels: Good[] = [], notes: Note[] = [], wagons: Wagon[] = [];
  lists.forEach((list, i) => {
    const y = (i + 0.5) * pitch, color = jackets[i % jackets.length];
    if (!list) return;
    const count = String(list.length), tail = 12 + 7 * count.length, on = goodsOn(list, 14, y, width - 26 - tail, 22, chip);
    wagons.push([8, y, width - 16, 28, color]);
    labels.push(...on.labels);
    notes.push([width - 14, y + 4.5, count, "#ffffff", "end"]);
    if (on.shown < list.length) notes.push([14 + on.shown * (chip + 4), y + 3, "…", "#ffffff", "start"]);
  });
  const cars = lists.flatMap((list, i) => list?.length ? { list, color: jackets[i % jackets.length] } : []);
  if (ready && cars.length) {
    const gap = Math.min(7, 80 / cars.length), room = width - 12 - (cars.length - 1) * gap, least = Math.min(18, room / cars.length), spare = room - least * cars.length;
    const wide = Math.min(chip, (room - cars.length * 6) / total - 4);
    let x = 6;
    cars.forEach(({ list, color }, i) => {
      const w = wide >= 0.5 * chip ? list.length * (wide + 4) + 4 : least + spare * list.length / total;
      wagons.push([x, end, w, 30, color, i && gap]);
      if (wide >= 0.5 * chip) labels.push(...goodsOn(list, x + 4, end, w, 22, wide).labels);
      else if (w > 8 + 7.5 * String(list.length).length) notes.push([x + w / 2, end + 4.5, String(list.length), "#ffffff"]);
      x += w + gap;
    });
  }
  const panel = tray(width, height, labels, kind, p => {
    p.opening(0, 0, width, height, { fill: "#232d31" });
    p.draw.rect(1, height - strip, width - 2, strip - 1, { fill: "#141b1e" });
    p.rod(3, end + 17, width - 3, end + 17, 3);
    for (const [x, y, w, h, color, coupled] of wagons) {
      if (coupled) p.rod(x - coupled - 1, y + 6, x + 1, y + 6, 4, "brass");
      wagon(p, x, y, w, h, color);
    }
    for (const [x, y, text, color, align = "middle"] of notes) p.text(text, x, y, color, 12, align);
    lists.forEach((list, i) => p.note(!list && "—", { y: (i + 0.5) * pitch }));
    p.note(!total && "—", { y: lists.length ? end : pitch / 2 });
  }, p => p.lip(0, 0, width, height));
  return { panel, height, end };
}

export default node({
  name: "Chain", accent: "#8fc7ff",
  description: "Put lists end to end in one list",
  tags: ["join", "combine", "concatenate", "append", "merge", "extend", "flatten", "union", "array", "list", "prepend"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 5.5h5.4v7H1.8zM10.8 5.5h5.4v7h-5.4zM7.2 9h3.6"/>
  </svg>`,
  inputs: { list: () => input(optional(array(any())), null, "A list to join on, in order from the top.") },
  outputs() {
    const wired = rows(), type = common(wired.map(type => type && flat(type)), (a, b) => a.at === b.at
      ? `List ${b.at + 1} holds ${inWords(a.type, "many")} and ${inWords(b.type, "many")}`
      : `List ${b.at + 1} holds ${inWords(b.type, "many")}, but list ${a.at + 1} holds ${inWords(a.type, "many")}`);
    const lengths = wired.filter(type => type !== undefined).map(reach);
    const total = lengths.length ? lengths.reduce<number | undefined>((a, b) => a === undefined || b === undefined ? undefined : a + b, 0) : undefined;
    return { chain: output(array(type ?? any(), total), "The items of all lists in one list.") };
  },
  execute({ inputs }) {
    const types = rows(), lists = inputs.list.map((list, i) => laid(list, types[i])).filter(list => list !== null);
    return lists.length ? { chain: withGaps(lists.flat()) } : null;
  },
  display({ ports }) {
    const { panel, height, end } = face(ports.list.map(({ value, shape }) => laid(value, shape)), union(any(), ...ports.list.map(({ shape }) => flat(shape))));
    return [ui.column([
      instruments.mount(ui.fixed(width, height, panel), Object.fromEntries(ports.list.map(({ name }, i) => [name, (i + 0.5) * pitch])), { chain: end }),
      instruments.addInput("list"),
    ])];
  },
});
