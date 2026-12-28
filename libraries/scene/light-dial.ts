import { boolean, color, gp, input, number, rgba, typeOf, type Color, type Pull, type Sets, type Vector2, type Vector3 } from "@gemma/core";
import { light as rules, loose, memo } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, row, travel, type Pen } from "@gemma/ui";
import { handle, traced } from "@gemma/graphics/board.ts";
import { intensityOf, lightFrom, lights } from "./shapes.ts";
import { three } from "@gemma/graphics/matrices.ts";

interface Aimed { readonly rotation?: number | null; readonly tilt?: number | null; readonly cone?: number | null; readonly shadows: boolean | null; readonly intensity: number | null; readonly color: Color | null }
interface Beam { readonly rotation?: number; readonly tilt?: number; readonly intensity: number; readonly color: Color; readonly size: number; readonly shadows: boolean; readonly shadowDetail?: number }
const dish = 132, wide = 137, middle = dish / 2, knob = 8, ball = 44, ring = middle - 1 - knob - ball, behind = 75;
const radians = Math.PI / 180;

const marks = Array.from({ length: 24 }, (_, i) => {
  const angle = i * Math.PI / 12, on = (r: number) => gp.point([middle + r * Math.cos(angle), middle + r * Math.sin(angle)]);
  return `M${on(middle - (i % 6 ? 9 : 12))}L${on(middle - 5)}`;
}).join("");

function seat([x, y, z]: Vector3): Vector2 {
  const flat = Math.hypot(x, y), past = Math.min(1, (Math.acos(Math.max(-1, Math.min(1, z))) / radians - 90) / behind);
  const reach = z < 0 ? ball + ring * past : ball * flat;
  return flat > 1e-9 ? [middle + x / flat * reach, middle - y / flat * reach] : [middle, middle - reach];
}

function aim(at: Vector2, rotation: number, elevation: number): Sets {
  const under = memo(({ from, dx, dy }: Pull) => {
    const held = Math.hypot(from.x - at[0], from.y - at[1]) <= knob + 3;
    if (held && !dx && !dy) return { rotation, tilt: elevation };
    const px = (held ? at[0] : from.x) + dx - middle, py = middle - (held ? at[1] : from.y) - dy, reach = Math.hypot(px, py);
    const away = reach <= ball ? Math.asin(reach / ball) : (90 + behind * Math.min(1, (reach - ball) / ring)) * radians;
    const side = reach && Math.sin(away) / reach;
    const rounded = (angle: number) => moved(0, angle / radians, 1, { stops: 45 });
    const tilt = rounded(Math.asin(Math.max(-1, Math.min(1, py * side))));
    return { tilt, rotation: Math.abs(tilt) === 90 ? rotation : rounded(Math.atan2(px * side, Math.cos(away))) };
  });
  return { tilt: p => under(p).tilt, rotation: p => under(p).rotation };
}

export function rgb(color: Color, intensity: number) {
  const level = intensityOf(color, intensity);
  return gp.hex(three(k => rules.display(Math.min(1, rules.linear(Math.max(0, color[k])) * level))));
}

export function sphere(draw: Pen, [cx, cy]: Vector2, ball: number, [x, y, z]: Vector3, shade: (level: number) => string) {
  const steps = 86, side = z < 0 ? -1 : 1, flat = Math.max(1e-9, Math.hypot(x, y)), depth = Math.abs(z);
  const [ux, uy] = Math.hypot(x, y) > 1e-9 ? [side * x / flat, -side * y / flat] : [1, 0], turn = Math.atan2(uy, ux) / radians;
  const at = (along: number, across: number) => gp.point([cx + ball * (along * ux - across * uy), cy + ball * (along * uy + across * ux)]);
  const level = (step: number) => (Math.max(0, step - 1) / (steps - 1)) ** 2, paint = (step: number) => ({ fill: shade(level(step + 0.5)) });
  draw.circle(cx, cy, ball, paint(side > 0 ? 0 : steps - 1));
  for (let i = 1; i < steps; i++) {
    const step = side > 0 ? i : steps - i, out = side * level(step), size = Math.sqrt(1 - out * out);
    const tone = paint(side > 0 ? step : step - 1), arc = `A${gp.point([ball * size * depth, ball * size])} ${gp.round(turn)} `;
    const hidden = -out * depth / (size * flat);
    if (hidden >= 1) draw.circle(cx, cy, ball, tone);
    else if (hidden <= -1) {
      const [near, far] = [out * flat - size * depth, out * flat + size * depth].map(along => at(along, 0));
      draw.path(`M${near}${arc}1 0 ${far}${arc}1 0 ${near}Z`, tone);
    } else {
      const along = out / flat, across = size * Math.sqrt(1 - hidden * hidden);
      draw.path(`M${at(along, -across)}${arc}${hidden < 0 ? 1 : 0} 0 ${at(along, across)}` +
        `A${ball} ${ball} 0 ${out < 0 ? 1 : 0} 0 ${at(along, -across)}Z`, tone);
    }
  }
}

function dial({ rotation, tilt, color, intensity, cone }: Aimed) {
  const round = cone === 360, around = travel("around", round ? 1 : 0);
  const seen: Vector3 | null = round ? [0, 0, 1] : typeof rotation === "number" && typeof tilt === "number" ? lightFrom(rotation, tilt) : null;
  return canvas(dish, dish, p => {
    p.circle(middle, middle, middle, "glass");
    if (!color || intensity === null || !seen) return void p.circle(middle, middle, ball, "#3f4a4d");
    sphere(p, [middle, middle], ball, seen, t => rgb(color, intensity * (around + (1 - around) * t)));
    p.circle(middle, middle, ball + 0.5, { stroke: "#12191b", width: 1.8 });
    if (round) return;
    const at = seat(seen), onDrag = aim(at, rotation ?? 0, tilt ?? 0);
    p.circle(middle, middle, middle, { cursor: "crosshair", onDrag });
    const share = 1 - loose("rotation", "tilt");
    if (share) p.path(marks, { stroke: "quiet", width: 1.2, opacity: share });
    traced(p, gp.trail([[middle, middle], at]), share);
    handle(p, at, { r: knob, hitRadius: knob + 3, dot: "hand", onDrag });
  }).ports({ output: "light" });
}

const aimed = {
  rotation: input(number({ unit: "°" }), -20, "The compass direction the light comes from, in degrees."),
  tilt: input(number({ unit: "°" }), 50, "How high the light stands, in degrees; 90 is straight above."),
  intensity: input(number({ min: 0, unit: "%" }), 1, "How bright the light is, where 1 is normal."),
  color: input(color(), rgba(1, 1, 1), "The color of the light."),
  shadows: input(boolean({ names: ["No shadows", "Shadows"] }), true, "Whether things cast shadows in this light."),
  shadowDetail: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 1, "How finely the shadows are drawn; less is coarser and faster."),
};
export function lit(shadows: boolean, aims = true) {
  const { rotation, tilt, shadowDetail, ...always } = aimed;
  return { ...aims && { rotation, tilt }, ...always, ...(shadows || typeOf("shadows") !== undefined) && { shadowDetail } };
}
export const beam = ({ rotation = 0, tilt = 0, intensity, color, size, shadows, shadowDetail }: Beam) =>
  lights.from({ toward: lightFrom(rotation, tilt), color, intensity, size, shadows, detail: shadowDetail });

export function panel(given: Aimed, lamp = false) {
  const aims = given.cone !== 360 || typeOf("cone") !== undefined;
  return [
    row(column(
      aims && field("rotation", { step: 1 }).width(wide).height(34),
      aims && field("tilt", { step: 1, min: -90, max: 90 }).width(wide).height(34),
      field("intensity").width(wide).height(aims ? 34 : 57),
    ), dial(given)),
    field("color"), field("size", lamp ? { step: 1 } : {}), field("shadows"),
    (given.shadows || typeOf("shadows") !== undefined) && field("shadowDetail"),
  ];
}
