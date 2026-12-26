import { instruments, type Tools } from "@gemma/core";

export const viewOf = (time: number, least: number) => least * 2 ** Math.ceil(Math.log2(Math.max(1, time / least)));

export const rough = (i: number) => Math.abs(Math.sin(127.1 * i + 311.7) * 43758.5453) % 1;

export function seconds(p: Tools, x: number, foot: number, width: number, view: number) {
  const { grid, low } = instruments;
  p.path(`M${x} ${foot}h${width}`, grid, 1);
  for (let i = 1; i <= 4; i++) {
    const at = x + width * i / 4;
    p.line(at, foot, at, foot + 3, low, 1);
    if (i % 2 === 0) p.text(`${view * i / 4} s`, at, foot + 13.5, low, 10, i === 4 ? "end" : "middle");
  }
}
