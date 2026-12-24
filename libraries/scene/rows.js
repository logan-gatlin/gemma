import { gp, instruments, ui } from "@gemma/core";

export const plural = (n, one) => n.toLocaleString("en") + " " + one + (n === 1 ? "" : "s");
const print = (text, color) => gp.text(text).fontSize(13).weight(600).color(color);
export const letters = (axes, cell = 80) => ui.row(axes.map(i => ui.fixed(cell, 14,
  gp.row().sizeFull().justifyCenter().child(print("XYZ"[i], instruments.axisInk[i])))));
const shut = width => ui.fixed(width, 28, instruments.face(width, 28, p => {
  p.draw.rect(0, 0, width, 28, { radius: 3, fill: "#c4cccb", stroke: "#adb6b6" });
  p.line(width / 2 - 5, 14, width / 2 + 5, 14, "#8f9998", 1.4);
}));
export const glass = paint => gp.canvas(({ draw, width, height }) => {
  draw.rect(0, 0, width, height, { radius: 4, fill: "#101718" });
  draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: gp.linear("#111b1f", "#233436") });
  paint(draw, width, height);
});
export const reading = (text, live, width = 212) => ui.fill({ width, height: 28 }, glass((draw, width) =>
  draw.text(width / 2, 19, text, { size: 14, align: "middle", color: live ? instruments.mint : instruments.dim })));
export function fields(context, key, axes, width = 80) {
  const { connected, value } = context.ports[key];
  if (connected && typeof value === "number") return [ui.readout(ui.input(key), { label: "", compact: true })];
  return axes.map(i => {
    if (i === null || connected && value?.length <= i) return shut(width);
    const paint = (p, n, entry) => {
      p.draw.rect(0.5, 0.5, width - 1, 27, { radius: 3, fill: connected ? "#c3d9d2" : "#fffdf3", stroke: entry ? "#b23b23" : "#a4acab" });
      p.number(n, { x: 6, width: width - 12, compact: true, slots: 1, size: 14, color: connected ? "#145947" : instruments.ink,
        unit: key === "turn" ? "°" : "", unitColor: instruments.ink, entry });
    };
    if (connected) return ui.fixed(width, 28, instruments.face(width, 28, p => paint(p, value?.[i] ?? null)));
    return instruments.numberFace(context, key, { width, height: 28, inlineEntry: true, path: [i], step: key === "turn" ? 1 : 0.01 },
      (p, r) => paint(p, r.value, r.entry));
  });
}

export function dots(draw, places, size, fill) {
  const at = n => (n - size / 2).toFixed(1), square = `h${size}v${size}h${-size}Z`;
  for (let i = 0; i < places.length; i += 1600)
    draw.path(places.slice(i, i + 1600).map(([x, y]) => `M${at(x)} ${at(y)}${square}`).join(""), { fill, nonzero: true });
}
