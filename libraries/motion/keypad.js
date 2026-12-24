import { gp, instruments, ui } from "@gemma/core";
import { shapes } from "./curve.js";

const size = 108, center = size / 2, reach = 32;
const directions = [[0, 1], [1, 0], [0, -1], [-1, 0]];

function rocker() {
  const plate = instruments.face(size, size, ({ draw }) => {
    const disc = (r, fill, y = 0) => draw.circle(center, center + y, r, { fill });
    disc(54, gp.linear("#717779", "#ffffff"));
    disc(52.5, gp.linear("#262c30", "#596064"));
    disc(49, "#161c20");
    const cross = (y, fill, thickness) => {
      const outline = directions.flatMap(([dx, dy]) => [[14, -14], [44, -14], [46, -12], [46, 12], [44, 14]]
        .map(([along, side]) => [center + dx * along + dy * side, center + y - dy * along + dx * side]));
      draw.path("M" + outline.join("L") + "Z", { fill, stroke: fill, strokeWidth: thickness, round: true });
    };
    cross(2.5, "#070b0d", 3);
    cross(-1, "#818b91", 3);
    cross(0, "#242d32", 3);
    cross(-1, "#485157", 1);
    disc(12, gp.linear("#1c2226", "#697479"));
    disc(10.5, gp.linear("#272f34", "#505b61"));
    for (const [dx, dy] of directions) {
      const point = (along, side) => [center + dx * (reach + along) + dy * side, center - dy * (reach + along) + dx * side];
      draw.path("M" + [point(6, 0), point(-4, 7), point(-4, -7)].join("L") + "Z", { fill: "#f4f2df" });
    }
  });
  const board = gp.div().relative().sizeFull().child(plate);
  for (const [dx, dy] of directions) {
    const x = center + dx * reach, y = center - dy * reach;
    board.child(gp.div().absolute().left(x - 16).top(y - 16).size(32, 32).rounded(5)
      .cursor("pointer").hover({ bg: "#ffffff18" }).active({ bg: "#00000048" })
      .onPress(ui.action("nudge", { dx, dy })));
  }
  return ui.fixed(size, size, board);
}

const labels = { hold: "Hold", linear: "Linear", bezier: "Bézier" };

function key(name, label, color, disabled = false) {
  const cap = gp.row().absolute().inset(0).justifyCenter()
    .child(instruments.keycap(false, disabled ? "#c3c9c9" : color))
    .child(gp.text(label).weight(600).fontSize(13).color(disabled ? "#747e82" : "#ffffff"));
  if (disabled) cap.cursor("OperationNotAllowed");
  else cap.cursor("pointer").onPress(ui.action(name)).hover({ opacity: 0.9 })
    .active({ inset: { top: "2px", bottom: "-2px" } });
  return gp.div().relative().flex1().height("100%").bg("#22292d").rounded(6)
    .child(gp.div().absolute().inset(1.5).rounded(4).overflowHidden().child(cap));
}

export function keypad({ keys }, stretch) {
  const gutter = 12, inset = 2, width = instruments.paper.width - size - gutter, height = (size - gutter) / 2;
  const selector = instruments.bank(ui.action("shape"), shapes, {
    value: keys[stretch].shape ?? "bezier", labels: shapes.map(shape => labels[shape]), width: width - 2 * inset,
  });
  const buttons = gp.row().sizeFull().gap(2 * inset).paddingX(inset)
    .child(key("add", "+ Point", "#4e666d"))
    .child(key("remove", "Delete", "#c74a3d", keys.length <= 2));
  const gap = gutter + (height - selector.height) / 2;
  const pad = ui.column([{ ...selector, grow: false }, ui.fixed(width, height, buttons)], { gap, align: "center" });
  return ui.row([pad, rocker()], { gap: gutter, align: "end" });
}
