import { gp, type Pull } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { canvas, travel } from "@gemma/ui";

export const steps = 16, perBeat = 4;
const width = 428, height = 70, pitch = 26, gap = 5, wide = pitch - 3, beat = perBeat * pitch + gap, top = 17, tall = 48, lamp = 6;
const places = Array.from({ length: steps }, (_, i) => i * pitch + Math.floor(i / perBeat) * gap);
const under = (x: number) => {
  const first = perBeat * clamp(Math.floor((x + 4) / beat), 0, steps / perBeat - 1);
  return first + clamp(Math.floor((x + 1.5 - places[first]) / pitch), 0, perBeat - 1);
};

function sweep(pads: readonly (boolean | null)[]) {
  let low = steps, high = -1;
  return ({ from, x }: Pull) => {
    const first = under(from.x), now = under(x);
    low = Math.min(low, first, now), high = Math.max(high, first, now);
    return places.map((_, i) => i < low || i > high ? !!pads[i] : !pads[first]);
  };
}

export function row(pads: readonly (boolean | null)[], step: number | null, on: boolean) {
  return canvas(width, height, p => {
    const flash = places.map((_, i) => travel(`flash${i}`, on && i === step ? 1 : 0, on && i === step ? 0 : 240));
    places.forEach((x, i) => {
      if (flash[i]) p.rect(x, top, wide, tall + 3, { radius: 6, fill: gp.fade("#ffb45f", flash[i]), glow: 14 });
    });
    places.forEach((x, i) => {
      const here = i === step, lit = travel(`lit${i}`, pads[i] ? 1 : 0, 120);
      const y = top + 2.4 * travel(`push${i}`, here && on ? 1 : 0, here && on ? 40 : 160), middle = x + wide / 2;
      p.circle(middle, lamp, 4.6, ["#5b6568", "#ffffff"]);
      p.circle(middle, lamp, 3.6, here ? { fill: "#ff4a30", glow: 9 } : "#3d1a17");
      p.rect(x - 1, top - 1, wide + 2, tall + 5, { radius: 6.5, fill: ["#4b5558", "#ffffff"] });
      p.rect(x, top, wide, tall + 3, { radius: 5.5, fill: "#0e1416" });
      const body = gp.blend(gp.blend("#4c575b", "#f39a3c", lit), "#ffe2ae", 0.8 * flash[i]);
      p.rect(x + 0.8, y + 0.8, wide - 1.6, tall - 1.6, { radius: 5, fill: gp.blend(body, "#000000", 0.42) });
      p.rect(x + 0.8, y + 0.8, wide - 1.6, tall - 4.4, { radius: 5, fill: [gp.blend(body, "#ffffff", 0.24), body] });
      p.rect(x + 3.4, y + 3.4, wide - 6.8, tall - 10, { radius: 3.8, fill: [gp.blend(body, "#000000", 0.12), gp.blend(body, "#ffffff", 0.14)] });
    });
  }).cursor("pointer").onDrag({ pads: sweep(pads) }).ports({ input: "position", output: "on", at: (top + tall / 2) / height });
}
