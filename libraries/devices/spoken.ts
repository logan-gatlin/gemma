import { instruments, ui, type Kind } from "@gemma/core";

const { dim, low, mint } = instruments, size = 13;
export const width = 236, height = 82, middle = 28;

export const valueOf = (name: string) => `page:${name.replaceAll("?", "%3F")}` as const;

function called(name: string, room: number) {
  const quoted = JSON.stringify(name), wide = (text: string) => size * instruments.measure(text);
  if (wide(quoted) <= room) return quoted;
  let end = quoted.length - 1;
  while (end > 1 && wide(quoted.slice(0, end) + '…"') > room) end--;
  return quoted.slice(0, end).toWellFormed() + '…"';
}

export function plate(value: unknown, shape: Kind, name: string, way: "in" | "out") {
  const word = called(name, 110);
  return ui.fixed(width, height, instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.value(value, { x: 12, y: middle, width: width - 24, size: 24, height: 30, color: mint, shape });
    p.line(12, 53, width - 12, 53, dim, 1);
    p.text(way === "in" ? `scene.set(${word}, …)` : `scene.get(${word})`, width / 2, 71, low, size, "middle", width - 16);
  }));
}
