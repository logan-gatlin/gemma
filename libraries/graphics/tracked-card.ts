import { gp, type Numbers, type Picture, type Points, type Vector2, type Vector3 } from "@gemma/core";
import { canvas, type Pen } from "@gemma/ui";

export type Joints = Points<{ readonly position: Vector3 }>;
export const wide = 304;
export const glass = { width: wide, height: 176 };
const dark = "#0b1013c0";
const line = (chains: readonly Numbers[], at: readonly Vector2[]) => chains.map(chain => gp.trail(chain.map(i => at[i]))).join("");

export interface Doll {
  readonly at: readonly Vector2[]; readonly names: readonly (string | null)[]; readonly seen: boolean;
  readonly key?: { readonly name: string; readonly text: string; readonly x: number }; readonly behind?: (p: Pen) => void; readonly lines?: string;
}
export interface Figure { readonly list: Joints; readonly lit: Numbers; readonly tag?: { readonly text: string; readonly on: Numbers; readonly below: number } }

export function picture(image: Picture | undefined, figures: readonly Figure[], chains: readonly Numbers[]) {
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
        if (!tag) continue;
        const [u, v] = [0, 1].map(axis => tag.on.reduce((sum, i) => sum + at[i][axis], 0) / tag.on.length), [x, y] = gp.within([u, v + tag.below], glass, 14);
        p.circle(x, y, 8, "cable");
        p.show(tag.text, x - 8, y - 8, 16, 16, { color: "#101c20", size: 12 });
      }
    });
  });
}

export function board(height: number, dolls: readonly Doll[], chains: readonly Numbers[], picked: readonly string[]) {
  const toggle = (name: string) => ({ picks: picked.includes(name) ? picked.filter(other => other !== name) : [...picked, name] });
  return canvas(wide, height, p => {
    p.rect(0, 0, wide, height, "glass");
    for (const { at, names, seen, key, behind, lines = line(chains, at) } of dolls) {
      behind?.(p);
      p.path(lines, { stroke: seen ? "cable" : "faint", width: 2 });
      at.forEach(([x, y], i) => {
        const name = names[i], lit = !!name && picked.includes(name);
        if (!name) return;
        p.circle(x, y, 5, { fill: lit ? "hand" : "#101c20", stroke: lit ? "hand" : seen ? "bright" : "quiet", width: 1.6 });
        p.circle(x, y, 9, { onPress: toggle(name), cursor: "pointer" });
      });
      if (key) p.show(key.text, key.x - 46, height - 36, 92, 29, { fill: picked.includes(key.name) ? "down" : "key", onPress: toggle(key.name) });
    }
  });
}

export function strip(name: string, value: Joints | Vector2 | undefined, picked: readonly string[]) {
  return canvas(wide, 46, p => {
    p.rect(0, 0, wide, 46, "glass");
    p.show("×", 6, 6, 34, 34, { size: 20, fill: "key", onPress: { picks: picked.filter(other => other !== name) } });
    p.show(name, 50, 4, wide - 60, 17, { color: "quiet", size: 12, align: "start" });
    p.show(value && ("position" in value ? `${value.length} points` : value.map(Math.round).join(", ")), 50, 21, wide - 60, 21, { color: "cable", align: "start" });
  }).ports({ output: name });
}
