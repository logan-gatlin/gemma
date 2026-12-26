import { instruments, node, number, output, ui } from "@gemma/core";
import { arrived, clamp } from "@gemma/core/internal.ts";

const width = 212, height = 112, left = 12, span = width - 2 * left, strip = 40, usual = 60, most = 120;

const face = (rate: number) => instruments.face(width, height, p => {
  const { mint, low } = instruments, shown = clamp(Math.round(rate), 1, most), cell = span / shown, gap = Math.min(3, cell * 0.35);
  p.well(0, 0, width, height);
  p.number(rate, { x: left, y: 21, width: 76, size: 25, digits: 4, align: "start", color: mint });
  p.text("per second", width - left, 26, low, 13, "end");
  p.draw.path(Array.from({ length: shown }, (_, i) => `M${left + i * cell} ${strip}h${cell - gap}v26h${gap - cell}Z`).join(""), { fill: mint + "b0" });
  p.span(left, strip + 38, width - left, strip + 38, low);
  p.text("1 second", width / 2, height - 14, low, 12, "middle");
});

export default node({
  name: "Frame Rate", description: "Measure how many new pictures are shown each second",
  tags: ["fps", "frames per second", "speed", "performance", "slow", "lag", "stutter", "quality", "phone", "web", "website", "measure", "input"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3.2 14.2a7.2 7.2 0 1 1 11.6 0M9 10.4l3-3.8"/><circle cx="9" cy="10.4" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7bbcff",
  outputs: { rate: output(number(), "How many new pictures are shown each second, or the frame rate of the film in a film.") },
  connect({ watch, emit }) {
    watch("Frame rate", (rate: number) => emit({ rate }));
  },
  inFilm: true,
  execute: () => arrived() ?? { rate: usual },
  display: ({ outputs }) => [instruments.mount(ui.fixed(width, height, face(outputs.rate ?? usual)), {}, { rate: 21 })],
});
