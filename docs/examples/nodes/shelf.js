import { any, array, gp, input, instruments, itemOf, number, output, ui } from "@gemma/core";

const width = 264, height = 124, most = 8, wide = 52, high = 34;

function shelf(list, kind) {
  const goods = list.slice(0, most).map((value, i) => ({
    value,
    x: 38 + (i % 4) * 63,
    y: 32 + Math.floor(i / 4) * 56,
    width: wide,
    height: high,
  }));
  return instruments.tray(width, height, goods, kind, ({ draw, note, cast }) => {
    draw.rect(0, 0, width, height, { radius: 6, fill: gp.linear("#6b4226", "#8b5a35") });
    for (const y of [50, 106]) {
      draw.rect(4, y, width - 8, 7, { radius: 2, fill: "#b98154", shadow: cast(2) });
    }
    if (!list.length) note("Nothing on the shelf", { y: 78, color: "#e8cfb8" });
  });
}

export default {
  name: "Shelf",
  description: "Show the first eight things of a list, and count them all",
  accent: "#b98154",
  inputs: { things: input(array(any()), null, "What to put on the shelf.") },
  outputs: { count: output(number(), "How many things there are.") },
  execute({ inputs: { things } }) {
    return { count: things ? things.length : null };
  },
  display({ ports: { things } }) {
    const drawing = shelf(things.value ?? [], itemOf(things.shape));
    return [ui.ports(ui.fixed(width, height, drawing), { input: "things", output: "count" })];
  },
};
