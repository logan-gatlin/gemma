import { gp, instruments, ui, type Named, type Vector2 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import type { Keys, Shape } from "./keys.ts";

export const width = 364, height = 188;
const rim = 6, scale = 12, edge = rim + scale, left = edge + 10, right = width - left, zero = 136;
export const time = right - left, unit = 84;
export const place = ([at, value]: Vector2): Vector2 => [left + time * at, zero - unit * value];

const lcd = "#c3d1a5", ink = "#182f2c", frame = "#303b3d";

interface Stretch { readonly shape: Shape; readonly points: readonly Vector2[] }
interface Shown {
  readonly selected: number;
  readonly stretch: number;
  readonly stretches: readonly Stretch[];
  readonly arms: readonly { readonly from: Vector2; readonly to: Vector2 }[];
  readonly progress: number | null;
  readonly value: number | null;
}
type Pinned = Shown & { readonly pins: readonly Vector2[] };

function runs(stretches: readonly Stretch[]) {
  const done: Vector2[][] = [], first = place(stretches[0].points[0]), last = place(stretches[stretches.length - 1].points[3]);
  let run: Vector2[] = [[edge, first[1]], first];
  for (const { shape, points } of stretches) {
    const [a, b, c, d] = points.map(place);
    if (shape === "Hold") {
      done.push([...run, [d[0], a[1]]]);
      run = [d];
    } else if (shape === "Linear") run.push(d);
    else {
      const steps = Math.max(6, Math.ceil((Math.abs(d[0] - a[0]) + Math.abs(d[1] - a[1])) / 5));
      for (let i = 1; i <= steps; i++) {
        const s = i / steps, r = 1 - s, at = (k: number) => r * r * r * a[k] + 3 * r * r * s * b[k] + 3 * r * s * s * c[k] + s * s * s * d[k];
        run.push([at(0), at(1)]);
      }
    }
  }
  run.push([width - edge, last[1]]);
  return [...done, run];
}

export function nearest(stretches: readonly Stretch[], [x, y]: Vector2) {
  let best = { distance: Infinity, time: 0 };
  for (const run of runs(stretches)) for (let i = 1; i < run.length; i++) {
    const [a, b] = run[i - 1], [c, d] = run[i], length = (c - a) ** 2 + (d - b) ** 2;
    const s = length && clamp(((x - a) * (c - a) + (y - b) * (d - b)) / length);
    const point = [a + s * (c - a), b + s * (d - b)], distance = Math.hypot(point[0] - x, point[1] - y);
    if (distance < best.distance) best = { distance, time: (point[0] - left) / time };
  }
  return best;
}

function beads(stretches: readonly Stretch[]) {
  const places: Vector2[] = [], pitch = 9;
  for (const run of runs(stretches)) {
    let ahead = pitch / 2;
    for (let i = 1; i < run.length; i++) {
      const [a, b] = run[i - 1], [c, d] = run[i], length = Math.hypot(c - a, d - b);
      for (; ahead <= length; ahead += pitch) places.push([a + (c - a) * ahead / length, b + (d - b) * ahead / length]);
      ahead -= length;
    }
  }
  return places;
}

const hair = (progress: number) => Math.max(edge + 5, Math.min(width - edge - 5, left + time * progress));

const sheet = () => instruments.face(width, height, ({ draw, path, text }) => {
  draw.rect(0, 0, width, height, { fill: frame });
  draw.rect(rim - 1, 0, width - 2 * rim + 2, height, { fill: "#1b2525" });
  draw.rect(rim, 0, width - 2 * rim, height, { fill: lcd });
  let grid = "", ticks = "";
  for (let i = 0; i <= 20; i++) {
    const x = left + time * i / 20, r = i % 5 ? 2 : 4;
    for (let j = -5; j <= 15; j++) grid += `M${gp.point([x, zero - unit * j / 10])}h0.4`;
    ticks += `M${gp.point([x, zero - r])}v${2 * r}`;
  }
  for (let j = -5; j <= 15; j++) ticks += `M${gp.point([left - 2, zero - unit * j / 10])}h4`;
  path(grid, "#536c5b88", 1);
  path(ticks, "#526656", 1);
  path(`M${left} 1V${height - 1}M${edge} ${zero}H${width - edge}`, "#415948", 1.2);
  path(`M${left} ${zero - unit}H${right}V${zero}`, "#60735d88", 0.9);
  const label = rim + scale / 2;
  text("0", label, zero - 6, ink, 11);
  text("1", label, zero - unit - 6, ink, 11);
  text("1", width - label, zero + 16, ink, 11);
});

const wire = ({ pins, stretch, stretches, arms, progress }: Pinned) => instruments.face(width, height, ({ path }) => {
  let chosen = "", others = `M${edge} ${pins[0][1]}H${pins[0][0]}M${gp.point(pins[pins.length - 1])}H${width - edge}`, steps = "";
  stretches.forEach(({ shape, points }, i) => {
    const [a, b, c, d] = points.map(place);
    const piece = "M" + gp.point(a) + (shape === "Hold" ? `H${d[0]}` : shape === "Linear" ? "L" + gp.point(d) : "C" + [b, c, d].map(gp.point).join(" "));
    if (i === stretch) chosen = piece;
    else others += piece;
    if (shape === "Hold") for (let y = Math.min(a[1], d[1]) + 4; y < Math.max(a[1], d[1]) - 3; y += 5) steps += `M${gp.point([d[0], y])}v1.5`;
  });
  if (steps) path(steps, "#455e4f", 1.3);
  for (const { from, to } of arms) path(gp.trail([from, to].map(place)), "#53695a", 1.4);
  path(others, ink, 1.6);
  path(chosen, ink, 3.8);
  if (progress !== null) path(`M${hair(progress)} 0V${height}`, "#a13729", 1.2);
});

const works = ({ pins, selected, arms, progress, value }: Pinned) => instruments.face(width, height, ({ draw }) => {
  for (const { to } of arms) {
    const [x, y] = place(to);
    draw.rect(x - 4, y - 4, 8, 8, { fill: lcd, stroke: ink, strokeWidth: 1.6 });
  }
  pins.forEach(([x, y], i) => {
    if (i === selected) draw.circle(x, y, 9, { fill: lcd, stroke: ink, strokeWidth: 2 });
    draw.circle(x, y, 5.7, { fill: ink, stroke: lcd, strokeWidth: 1 });
  });
  if (progress !== null && value !== null) {
    const [x, y] = [hair(progress), place([0, value])[1]];
    draw.circle(x, y, 4.8, { fill: "#6d1509" });
    draw.circle(x, y, 3.8, { fill: "#de492e" });
  }
});

export function wireBoard({ keys, ...shown }: Shown & { readonly keys: Keys }, action: Named, rightPress: Named) {
  const pins = keys.map(({ at, value }) => place([at, value])), { stretches, arms } = shown;
  const spot = ([x, y]: Vector2, r: number, cursor: "DragCopy" | "grab", color: string) => gp.div().absolute().left(x - r).top(y - r).size(2 * r).rounded(r)
    .cursor(cursor).hover(look => look.bg(color));
  return ui.fixed(width, height, gp.div().sizeFull().relative().cursor("Arrow").onDrag(action).onRightPress(rightPress)
    .child(sheet())
    .child(gp.div().absolute().inset(0).child(wire({ pins, ...shown })))
    .children(beads(stretches).map(at => spot(at, 6, "DragCopy", "#20282b70")))
    .child(gp.div().absolute().inset(0).child(works({ pins, ...shown })))
    .children(arms.map(({ to }) => spot(place(to), 9, "grab", "#24463838")))
    .children(pins.map(at => spot(at, 11, "grab", "#24463838"))));
}

export function passage(progress: number | null, value: number | null) {
  const height = 36, middle = width / 2;
  return ui.ports(ui.fixed(width, height, instruments.face(width, height, p => {
    const { draw } = p, { linear } = gp;
    draw.rect(0, 0, width, height, { radius: 7, fill: linear("#596366", frame) });
    draw.rect(0, 7, width, height - 7, { fill: frame });
    draw.rect(rim - 1, rim - 1, width - 2 * rim + 2, height - rim + 1, { fill: "#1b2525" });
    draw.rect(rim, rim, width - 2 * rim, height - rim, { fill: linear("#90a07f", lcd) });
    draw.rect(rim, height - 1, width - 2 * rim, 1, { fill: ink });
    p.path(`M${middle - 6} 21h12m-5 -5l5 5l-5 5`, ink, 1.5);
    const figure = { y: 21, width: middle - 33, size: 16, color: ink };
    p.number(progress, { ...figure, x: 14 });
    p.number(value, { ...figure, x: middle + 19 });
  })), { input: "progress", output: "value", at: 21 / height });
}

export const foot = () => ui.fixed(width, 8, instruments.face(width, 8, ({ draw }) =>
  draw.path(`M0 0H${width}V1A7 7 0 0 1 ${width - 7} 8H7A7 7 0 0 1 0 1Z`, { fill: frame })));
