import { gp, instruments, ui } from "@gemma/core";

export const glass = paint => gp.canvas(({ draw, width, height }) => {
  draw.rect(0, 0, width, height, { radius: 4, fill: "#101718" });
  draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: gp.linear("#111b1f", "#233436") });
  paint(draw, width, height);
});
export const reading = (text, live, width = 212) => ui.fill({ width, height: 28 }, glass((draw, width) =>
  draw.text(width / 2, 19, text, { size: 14, align: "middle", color: live ? instruments.mint : instruments.dim })));
