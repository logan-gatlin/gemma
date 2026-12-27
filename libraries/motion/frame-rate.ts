import { node, number, output } from "@gemma/core";
import { frameRate, clamp } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

const width = 212, height = 94, left = 12, span = width - 2 * left, usual = 60, most = 120;

export default node({
  name: "Frame Rate", description: "Measure how many new pictures are shown each second",
  tags: ["fps", "frames per second", "speed", "performance", "slow", "lag", "stutter", "quality", "phone", "web", "website", "measure", "input"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3.2 14.2a7.2 7.2 0 1 1 11.6 0M9 10.4l3-3.8"/><circle cx="9" cy="10.4" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7bbcff",
  outputs: { rate: output(number(), "How many new pictures are shown each second, or the frame rate of the film in a film.") },
  execute: () => ({ rate: frameRate() || usual }),
  display(_, outputs) {
    const rate = outputs.rate ?? usual, shown = clamp(Math.round(rate), 1, most), cell = span / shown, gap = Math.min(3, cell * 0.35);
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.show(rate, left, 2, span, 40, { size: 28, unit: "fps", color: "cable" });
      p.path(Array.from({ length: shown }, (_, i) => `M${left + i * cell} 44h${cell - gap}v21h${gap - cell}Z`).join(""), { fill: "cable", opacity: 0.75 });
      p.path(`M${left} 72v5h76M${width - left} 72v5h-76`, { stroke: "quiet" });
      p.show("1 s", 0, 67, width, 20, { color: "quiet" });
    }).ports({ output: "rate", at: 22 / height }));
  },
});
