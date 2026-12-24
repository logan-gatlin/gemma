import { gp, instruments, transforms, ui } from "@gemma/core";
import { project } from "./stage.js";
import { coordinates, mark, point, sizes, windowHeight } from "./table.js";

export const scopeWidth = 254;
const height = 150, square = 16;

export function scope({ width = scopeWidth, frames, mechanism, before = [], after = [], faint = 0, kind, editable, solid, result, count, label, fault }) {
  const view = solid ? v => project(v.length === 2 ? [...v, 0] : v) : v => [v[0], -v[1]];
  const axes = t => solid ? transforms.solid(t) : t, keys = solid ? ["x", "y", "z"] : ["x", "y"];
  const tips = t => keys.map(key => axes(t)[key].map((n, i) => n + axes(t).origin[i]));
  const left = 8, foot = 24, half = [(width - 8 - left) / 2, (height - 8 - foot) / 2];
  const middle = [left + half[0], 8 + half[1]];
  const all = [...frames.flatMap(({ of }) => [of.origin, ...tips(of)]), ...before, ...after].map(view);
  const need = all.reduce((n, [x, y]) => Math.max(n, Math.abs(x) * square / half[0], Math.abs(y) * square / half[1]), 0);
  const size = !need ? (editable ? 0.5 : 1) : sizes.find(n => n >= need * (1 - 1e-9) && n >= (editable ? 0.5 : 1e-3)) ?? sizes.at(-1);
  const px = v => { const [x, y] = view(v); return [middle[0] + x / size * square, middle[1] + y / size * square]; };
  const window = height + 6, tall = count ? window + windowHeight : height;

  const screen = instruments.face(width, tall, p => {
    const { draw, path, line, text } = p;
    p.well(0, 0, width, height);
    if (solid) {
      let floor = "";
      for (let i = -4; i <= 4; i++) {
        const k = i * size, end = 4 * size;
        floor += `M${point(px([k, 0, -end]))}L${point(px([k, 0, end]))}M${point(px([-end, 0, k]))}L${point(px([end, 0, k]))}`;
      }
      path(floor, "#2c4746", 0.8);
      line(...px([0, 0, 0]), ...px([0, 3.6 * size, 0]), "#4f7270", 1);
    } else {
      let grid = "";
      for (let x = middle[0] % square; x < width - 5; x += square) if (x > 5) grid += `M${x} 5V${height - 5}`;
      for (let y = middle[1] % square; y < height - 5; y += square) if (y > 5) grid += `M5 ${y}H${width - 5}`;
      path(grid, "#263f40", 0.8);
      path(`M${middle[0]} 5V${height - 5}M5 ${middle[1]}H${width - 5}`, "#4f7270", 1);
    }
    const arrow = (from, to, color, weight) => {
      const dx = to[0] - from[0], dy = to[1] - from[1], length = Math.hypot(dx, dy);
      if (length < 1) return;
      const a = dx / length, b = dy / length, head = Math.min(7, length), w = head * 0.5;
      line(...from, to[0] - a * head * 0.7, to[1] - b * head * 0.7, color, weight);
      const base = [to[0] - a * head, to[1] - b * head];
      draw.path(`M${point(to)}L${point([base[0] - b * w, base[1] + a * w])}L${point([base[0] + b * w, base[1] - a * w])}Z`, { fill: color });
    };
    if (mechanism) mechanism(p, px, tips);
    else {
      const zero = px([0, 0, 0]);
      const vector = (v, color, weight) => {
        const end = px(v), dx = end[0] - zero[0], dy = end[1] - zero[1], length = Math.hypot(dx, dy);
        if (kind === "Normal" && length > 0) {
          const a = -dy / length, b = dx / length, [x, y] = zero;
          line(x - 22 * a, y - 22 * b, x + 22 * a, y + 22 * b, color, weight + 1);
          path(`M${x + 6 * a} ${y + 6 * b}l${6 * b} ${-6 * a}l${-6 * a} ${-6 * b}`, color, 1);
        }
        arrow(zero, end, color, weight);
      };
      const shade = (color, i) => i < faint ? color + "80" : color;
      before.forEach((v, i) => {
        if (kind === "Point" && after[i]) line(...px(v), ...px(after[i]), shade("#88b9ae", i), i < faint ? 1 : 1.3);
        if (kind !== "Point") vector(v, shade(instruments.amber, i), i < faint ? 1 : 1.5);
        draw.circle(...px(v), i < faint ? 3 : 5, { stroke: shade(instruments.amber, i), strokeWidth: i < faint ? 1.2 : 1.6, fill: instruments.glass });
      });
      after.forEach((v, i) => {
        if (kind !== "Point") vector(v, shade(instruments.mint, i), i < faint ? 1.4 : 2.3);
        if (kind === "Point" || Math.hypot(...v) === 0) draw.circle(...px(v), i < faint ? 2.4 : 3.4, { fill: shade(instruments.mint, i) });
      });
    }
    if (all.length) text(12, height - 11, mark(size) + " per square", instruments.low, 11, "start");
    if (count) coordinates(p, window, result, count, { label, fault });
  });
  const board = gp.div().relative().sizeFull().child(screen.absolute().inset(0));
  if (editable && before.length) {
    const [x, y] = px(before[0]);
    board.child(gp.div().absolute().left(x - 12).top(y - 12).size(24).cursor("grab")
      .onDrag(ui.action("move", { unit: 24 * size / square, solid })));
  }
  return { board, face: ui.fixed(width, tall, board), tall, window: (window + windowHeight / 2) / tall, at: y => y / tall };
}
