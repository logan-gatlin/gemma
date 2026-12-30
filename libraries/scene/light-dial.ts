import { gp, rgba, type Box, type Degrees, type Names, type Percent, type Span, type Color, type Handler, type Vector2, type Vector3 } from "@gemma/core";
import { light as rules, loose, plugged } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, plate, row, travel, type Pen } from "@gemma/ui";
import { handle, traced } from "@gemma/graphics/board.ts";
import { intensityOf, lightFrom, lights } from "./shapes.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Aimed = { readonly [K in keyof Source]: Source[K] | null } & { readonly size: number | null; readonly cone?: number | null };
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

function aim(at: Vector2, rotation: number, elevation: number): Handler {
  return ({ from, dx, dy }) => {
    const held = Math.hypot(from.x - at[0], from.y - at[1]) <= knob + 3;
    if (held && !dx && !dy) return { rotation, tilt: elevation };
    const px = (held ? at[0] : from.x) + dx - middle, py = middle - (held ? at[1] : from.y) - dy, reach = Math.hypot(px, py);
    const away = reach <= ball ? Math.asin(reach / ball) : (90 + behind * Math.min(1, (reach - ball) / ring)) * radians;
    const side = reach && Math.sin(away) / reach;
    const rounded = (angle: number) => moved(0, angle / radians, 1, { stops: 45 });
    const tilt = rounded(Math.asin(Math.max(-1, Math.min(1, py * side))));
    return { tilt, rotation: Math.abs(tilt) === 90 ? rotation : rounded(Math.atan2(px * side, Math.cos(away))) };
  };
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
    const at = seat(seen), onDrag = plugged("rotation") && plugged("tilt") ? { rotation, tilt } : aim(at, rotation ?? 0, tilt ?? 0);
    p.circle(middle, middle, middle, { cursor: "crosshair", onDrag });
    const share = 1 - loose("rotation", "tilt");
    if (share) p.path(marks, { stroke: "quiet", width: 1.2, opacity: share });
    traced(p, gp.trail([[middle, middle], at]), share);
    handle(p, at, { r: knob, hitRadius: knob + 3, dot: "hand", port: ["rotation", "tilt"], onDrag });
  }).ports({ output: "light" });
}

export class Source {
  rotation: Degrees = -20;
  tilt: Degrees = 50;
  intensity: Percent<0> = 1;
  color: Color = rgba(1, 1, 1);
  shadows: boolean & Names<["No shadows", "Shadows"]> = true;
  shadowDetail: Percent & Span<0, 1> = 1;
}

const aimed = ({ cone }: Aimed) => cone !== 360 || plugged("cone");
const detailed = ({ shadows }: Aimed) => shadows || plugged("shadows");

export function beam(given: Aimed) {
  const { intensity, color, size, shadows } = given;
  const { rotation, tilt } = aimed(given) ? given : { rotation: 0, tilt: 0 };
  const detail = detailed(given) ? given.shadowDetail : 1;
  if (rotation === null || tilt === null || !color || intensity === null || size === null || shadows === null || detail === null) return null;
  return lights.from({ toward: lightFrom(rotation, tilt), color, intensity, size, shadows, detail });
}

export function panel(given: Aimed, ...extra: Box[]) {
  const aims = aimed(given), detail = detailed(given);
  const card = plate(...extra,
    row(column(
      aims && field("rotation", { step: 1 }).width(wide).height(34),
      aims && field("tilt", { step: 1, min: -90, max: 90 }).width(wide).height(34),
      field("intensity").width(wide).height(aims ? 34 : 57),
    ), dial(given)),
    field("color"), field("size", given.cone !== undefined ? { step: 1 } : {}), field("shadows"),
    detail && field("shadowDetail"),
  );
  if (!aims) card.hide("rotation").hide("tilt");
  if (!detail) card.hide("shadowDetail");
  return card;
}
