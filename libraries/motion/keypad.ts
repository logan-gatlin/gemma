import { gp, instruments, ui, type Paint, type Vector2 } from "@gemma/core";
import { width as full } from "./curve-board.ts";
import { formOf, forms, nudge, type Keys, type Way } from "./keys.ts";

const size = 108, center = size / 2, reach = 32;
const directions = [[0, 1], [1, 0], [0, -1], [-1, 0]] as const;

function rocker(moves: (way: Way) => boolean) {
  const plate = instruments.face(size, size, ({ draw }) => {
    const disc = (r: number, fill: Paint, y = 0) => draw.circle(center, center + y, r, { fill });
    disc(54, gp.linear("#717779", "#ffffff"));
    disc(52.5, gp.linear("#262c30", "#596064"));
    disc(49, "#161c20");
    const cross = (y: number, fill: string, thickness: number) => {
      const outline = directions.flatMap(([dx, dy]) => [[14, -14], [44, -14], [46, -12], [46, 12], [44, 14]]
        .map(([along, side]): Vector2 => [center + dx * along + dy * side, center + y - dy * along + dx * side]));
      draw.path(gp.trail(outline, true), { fill, stroke: fill, strokeWidth: thickness, round: true });
    };
    cross(2.5, "#070b0d", 3);
    cross(-1, "#818b91", 3);
    cross(0, "#242d32", 3);
    cross(-1, "#485157", 1);
    disc(12, gp.linear("#1c2226", "#697479"));
    disc(10.5, gp.linear("#272f34", "#505b61"));
    for (const [dx, dy] of directions) {
      const point = (along: number, side: number): Vector2 => [center + dx * (reach + along) + dy * side, center - dy * (reach + along) + dx * side];
      draw.path(gp.trail([point(6, 0), point(-4, 7), point(-4, -7)], true), { fill: moves({ dx, dy }) ? "#f4f2df" : "#5b666b" });
    }
  });
  const board = gp.div().relative().sizeFull().child(plate);
  for (const [dx, dy] of directions) {
    const x = center + dx * reach, y = center - dy * reach;
    board.child(gp.div().absolute().left(x - 16).top(y - 16).size(32, 32).rounded(5)
      .hover(look => look.bg("#ffffff18")).active(look => look.bg("#00000048"))
      .onPress(moves({ dx, dy }) && ui.action("nudge", { dx, dy })));
  }
  return ui.fixed(size, size, board);
}

export function keypad({ keys, selected, stretch }: { readonly keys: Keys; readonly selected: number; readonly stretch: number }) {
  const gutter = 12, key = { width: full - size - gutter, height: (size - gutter) / 2 }, { at, value } = keys[selected];
  function moves(way: Way) {
    const next = nudge(keys, selected, way)[selected];
    return next.at !== at || next.value !== value;
  }
  return ui.column([
    ui.select("keys", { options: forms, from: formOf(keys, stretch), action: "shape", width: full }),
    ui.row([ui.column([
      instruments.springKeys([["add", "Add point"]], key),
      instruments.springKeys([["remove", "Remove point", keys.length <= 2]], key),
    ], { gap: gutter }), rocker(moves)], { gap: gutter }),
  ]);
}
