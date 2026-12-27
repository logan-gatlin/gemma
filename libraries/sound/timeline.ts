import type { Pen } from "@gemma/ui";

export const viewOf = (time: number, least: number) => least * 2 ** Math.ceil(Math.log2(Math.max(1, time / least)));

export const rough = (i: number) => Math.abs(Math.sin(127.1 * i + 311.7) * 43758.5453) % 1;

export function seconds(p: Pen, x: number, foot: number, width: number, view: number) {
  p.path([[x, foot], [x + width, foot]], { stroke: "faint" });
  for (let i = 1; i <= 4; i++) {
    const at = x + width * i / 4;
    p.path([[at, foot], [at, foot + 3]], { stroke: "quiet" });
    if (i % 2 === 0) p.show(view * i / 4, at, foot + 14, undefined, undefined, { unit: "s", color: "quiet", size: 11, align: i === 4 ? "end" : "center" });
  }
}
