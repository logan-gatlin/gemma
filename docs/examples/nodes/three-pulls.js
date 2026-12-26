import { boolean, instruments, number, output, ui, setting } from "@gemma/core";

const width = 212, height = 34;

const field = paint => instruments.face(width, height, p => {
  p.well(0, 0, width, height);
  paint(p);
});

function bar(share) {
  return field(({ draw }) => {
    draw.rect(2, 2, (width - 4) * share, height - 4, { radius: 3, fill: instruments.mint });
  });
}

const words = text => field(p => p.text(text, width / 2, 22, instruments.mint));

export default {
  name: "Three Pulls",
  description: "What a pull can do to a setting",
  accent: "#ffb45f",
  settings: {
    share: setting(number(), 0.4),
    turns: setting(number(), 12),
    up: setting(boolean(), false),
  },
  outputs: {
    share: output(number(), "How far the bar reaches, from 0 to 1."),
    turns: output(number(), "The number in the middle."),
    up: output(boolean(), "Whether the last field was pulled up."),
  },
  execute: ({ config }) => ({ ...config }),
  display({ config: { share, turns, up } }) {
    const slide = bar(share).cursor("ew-resize").onDrag(ui.slide("share"));
    const scrub = words(`${turns} turns`).onDrag(ui.scrub("turns", { step: 1, min: 0 }));
    const flick = words(up ? "Up" : "Down").cursor("ns-resize").onDrag(ui.flick("up"));
    return [
      ui.ports(ui.fixed(width, height, slide), { output: "share" }),
      ui.ports(ui.fixed(width, height, scrub), { output: "turns" }),
      ui.ports(ui.fixed(width, height, flick), { output: "up" }),
    ];
  },
};
