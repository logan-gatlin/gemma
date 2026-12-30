import { gp, type Vector2, all } from "@gemma/core";
import { clamp, frameRate } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";

const width = 212, height = 130, usual = 60, most = 120, middle = width / 2, pivot = 90, reach = 68, stop = 1.2;
const lean = (rate: number) => stop * (2 * clamp(rate / most) - 1);
const at = (rate: number, radius: number): Vector2 => [middle + radius * Math.sin(lean(rate)), pivot - radius * Math.cos(lean(rate))];
const ticks = Array.from({ length: 13 }, (_, i) => gp.trail([at(10 * i, reach - (i % 3 ? 5 : 10)), at(10 * i, reach)])).join("");
const rim = (from: number, to: number) => `M${gp.point(at(from, reach))}A${reach} ${reach} 0 0 1 ${gp.point(at(to, reach))}`;

type Result = {
  /** How many new pictures are shown each second, or the frame rate of the film in a film. */
  rate: number | null;
};

export default class FrameRate {
  static meta = {
    name: "Frame Rate", description: "Measure how many new pictures are shown each second",
    tags: ["fps", "frames per second", "speed", "performance", "slow", "lag", "stutter", "quality", "phone", "web", "website", "measure", "input"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3.2 14.2a7.2 7.2 0 1 1 11.6 0M9 10.4l3-3.8"/><circle cx="9" cy="10.4" r="1" fill="currentColor"/>
    </svg>`,
    accent: "#7bbcff",
  };

  execute(): Result[] {
    return [{ rate: frameRate() || usual }];
  }

  display() {
    const rate = all<FrameRate>().outputs[0]?.rate ?? usual, needle = travel("needle", clamp(rate, 0, most));
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, height, "paper");
      p.path(rim(0, 24), { stroke: "fault", width: 4 });
      p.path(ticks + rim(0, most), { stroke: "quiet", width: 1.6 });
      for (const n of [0, 30, 60, 90, 120]) p.show(String(n), ...at(n, reach + 11 + 5 * Math.abs(Math.sin(lean(n)))), undefined, undefined, { size: 12 });
      p.path([at(needle, -10), at(needle, reach - 4)], { stroke: "fault", width: 2.8, lift: 2 });
      p.circle(middle, pivot, 5.5, "screw");
      p.show(rate, 0, 98, width, 30, { size: 20, unit: "fps" });
    }).ports({ output: "rate" }));
  }
}
