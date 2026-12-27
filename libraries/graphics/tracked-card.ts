import { gp, type Numbers, type Picture, type Points, type Vector2, type Vector3 } from "@gemma/core";
import { canvas } from "@gemma/ui";

export type Joints = Points<{ readonly position: Vector3 }>;
const wide = 304;
export const glass = { width: wide, height: 176 };
const back: Vector2[] = [[77, 152], [101, 138], [118, 120], [131, 102], [139, 84], [98, 84], [106, 56], [111, 38], [114, 20], [77, 78], [78, 49], [78, 30], [78, 12], [56, 83], [51, 55], [48, 37], [44, 20], [37, 94], [29, 74], [22, 58], [15, 42]];
const drawn = [back, back.map(([x, y]): Vector2 => [wide - x, y])], dark = "#0b1013c0";
const line = (chains: readonly Numbers[], at: readonly Vector2[]) => chains.map(chain => gp.trail(chain.map(i => at[i]))).join("");

interface Hand { readonly side: string; readonly names: readonly string[]; readonly seen: boolean }
interface Figure { readonly list: Joints; readonly lit: Numbers; readonly tag: string }

export function picture(image: Picture | null, figures: readonly Figure[], chains: readonly Numbers[]) {
  return canvas(wide, glass.height, p => {
    p.rect(0, 0, wide, glass.height, "glass");
    const frame = p.show(image, 5, 5, wide - 10, glass.height - 10);
    if (!image) return;
    p.rect(4, 4, wide - 8, glass.height - 8, {}, () => {
      for (const { list, lit, tag } of figures) {
        const at = Array.from({ length: list.length }, (_, i) => frame.at([list.position[3 * i], list.position[3 * i + 1]])), path = line(chains, at);
        p.path(path, { stroke: dark, width: 4 });
        p.path(path, { stroke: "cable", width: 1.6 });
        for (const i of lit) p.circle(...at[i], 4.5, { fill: "hand", stroke: dark, width: 1.5 });
        const [x, y] = gp.within([at[0][0], at[0][1] + 12], glass, 14);
        p.circle(x, y, 8, "cable");
        p.show(tag, x - 8, y - 8, 16, 16, { color: "#101c20", size: 12 });
      }
    });
  });
}

export function board(hands: readonly Hand[], chains: readonly Numbers[], picked: readonly string[]) {
  const toggle = (name: string) => ({ picks: picked.includes(name) ? picked.filter(other => other !== name) : [...picked, name] });
  return canvas(wide, 198, p => {
    p.rect(0, 0, wide, 198, "glass");
    hands.forEach(({ side, names, seen }, i) => {
      const at = drawn[i], name = side + " hand";
      p.path(line(chains, at), { stroke: seen ? "cable" : "faint", width: 2 });
      at.forEach(([x, y], j) => {
        const lit = picked.includes(names[j]);
        p.circle(x, y, 5, { fill: lit ? "hand" : "#101c20", stroke: lit ? "hand" : seen ? "bright" : "quiet", width: 1.6 });
        p.circle(x, y, 9, { onPress: toggle(names[j]), cursor: "pointer" });
      });
      p.show(side, at[0][0] - 46, 162, 92, 29, { fill: picked.includes(name) ? "down" : "key", onPress: toggle(name) });
    });
  });
}

export function strip(name: string, value: Joints | Vector2 | null, picked: readonly string[]) {
  return canvas(wide, 46, p => {
    p.rect(0, 0, wide, 46, "glass");
    p.show("×", 6, 6, 34, 34, { size: 20, fill: "key", onPress: { picks: picked.filter(other => other !== name) } });
    p.show(name, 50, 4, wide - 60, 17, { color: "quiet", size: 12, align: "start" });
    p.show(value && ("position" in value ? `${value.length} points` : value.map(Math.round).join(", ")), 50, 21, wide - 60, 21, { color: "cable", align: "start" });
  }).ports({ output: name });
}
