import { gp, type Vector2 } from "@gemma/core";
import type { Button } from "./transport.ts";
import { resetKey, typeOf } from "@gemma/core/internal.ts";
import { canvas, travel } from "@gemma/ui";

const width = 212, height = 150, gauge = 100, total = 129, middle = width / 2, pivot = 88, reach = 64, stop = 1.15;
const dial = (angle: number, radius: number): Vector2 => [middle + radius * Math.sin(angle), pivot - radius * Math.cos(angle)];
const tick = (angle: number, length: number) => gp.trail([dial(angle, reach - length), dial(angle, reach)]);
const lean = (rate: number) => Math.sign(rate) * stop * Math.min(1, Math.log10(1 + 3 * Math.abs(rate)) / 3.2);

const marks = [1, 10, 100].flatMap(n => [n, -n]);
const major = [0, ...marks].map(n => tick(lean(n), 9)).join("");
const minor = marks.flatMap(n => [0.2, 0.5, 2, 5].map(part => tick(lean(n * part), 5))).join("");
const rim = `M${gp.point(dial(-stop, reach))}A${reach} ${reach} 0 0 1 ${gp.point(dial(stop, reach))}`;
const base = `M1 ${pivot + 2}H${middle - 22}Q${middle - 15} ${pivot + 2} ${middle - 13} ${pivot - 4}Q${middle - 8} ${pivot - 13} ${middle} ${pivot - 13}T${middle + 13} ${pivot - 4}Q${middle + 15} ${pivot + 2} ${middle + 22} ${pivot + 2}H${width - 1}V${gauge - 1}H1Z`;

export function dashboard(rate: number | null, sum: number | null, button: Button, reset?: boolean | null) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, gauge, "paper");
    p.path(minor, { stroke: "quiet" });
    p.path(major + rim, { stroke: "quiet", width: 1.6 });
    for (const n of [0, ...marks]) {
      const angle = lean(n);
      p.show(String(n).replace("-", "−"), ...dial(angle, reach + 11 + 6 * Math.abs(Math.sin(angle))), undefined, undefined, { size: 12 });
    }
    const angle = travel("needle", rate === null ? -1.45 : lean(rate), 300);
    if (rate !== null) p.path([dial(angle, 12), dial(angle, reach - 3)], { stroke: "fault", width: 2.8, lift: 2 });
    p.path(base, { fill: "#1b2224" });
    p.circle(middle, pivot, 4.8, "screw");
    const wired = typeOf("reset"), left = wired ? 0 : 44;
    p.rect(left, gauge + 8, width - left, height - gauge - 8, "glass");
    if (wired) p.show(reset, 6, total - 12, 24, 24);
    else p.show("↺", 0, total - 18, 36, 36, { ...resetKey(button.down), onDrag: ({ held }) => button.press(held) });
    const start = wired ? 32 : left + 10;
    p.show(sum, start, gauge + 8, width - start - 10, height - gauge - 8, { size: 25, align: "end" });
  }).ports({ input: "reset", output: "total", at: total / height });
}
