import { boolean, color, gp, input, instruments, number, typeOf, ui, type Color, type Face, type Hand, type Port, type Tools, type Vector2, type Vector3 } from "@gemma/core";
import { keysOf, light as rules } from "@gemma/core/internal.ts";
import { lightFrom } from "./shapes.ts";
import { three } from "@gemma/graphics/matrices.ts";

interface Aimed { readonly rotation: number | null; readonly tilt: number | null; readonly intensity: number | null; readonly color: Color | null }
interface Beam { readonly rotation?: number; readonly tilt?: number; readonly intensity: number; readonly color: Color; readonly size: number; readonly shadows: boolean; readonly shadowDetail?: number }
type Dialed = Face<{ readonly [K in keyof typeof aimed]: unknown }, { readonly [K in keyof typeof aimed]: Port }>;
const dish = 98, wide = 134, middle = dish / 2, knob = 7, ball = 32, ring = middle - 1 - knob - ball, behind = 75;
const radians = Math.PI / 180;

function seat([x, y, z]: Vector3): Vector2 {
  const flat = Math.hypot(x, y), past = Math.min(1, (Math.acos(Math.max(-1, Math.min(1, z))) / radians - 90) / behind);
  const reach = z < 0 ? ball + ring * past : ball * flat;
  return flat > 1e-9 ? [middle + x / flat * reach, middle - y / flat * reach] : [middle, middle - reach];
}

export function aim({ start: { rotation, tilt }, taken, turned }: Pick<Hand, "taken" | "turned"> & { readonly start: Pick<Aimed, "rotation" | "tilt"> }) {
  if (rotation === null || tilt === null) return {};
  const at = taken(seat(lightFrom(rotation, tilt)), knob + 2);
  if (!at) return {};
  const px = at[0] - middle, py = middle - at[1], reach = Math.hypot(px, py);
  const away = reach <= ball ? Math.asin(reach / ball) : (90 + behind * Math.min(1, (reach - ball) / ring)) * radians;
  const side = reach && Math.sin(away) / reach;
  const toward = [px * side, py * side, Math.cos(away)];
  const lean = turned(Math.asin(Math.max(-1, Math.min(1, toward[1]))) / radians, 0);
  return { tilt: lean, rotation: Math.abs(lean) === 90 ? rotation : turned(Math.atan2(toward[0], toward[2]) / radians, 0) };
}

const rgb = (color: Color, level: number) => gp.hex(three(k => rules.display(Math.min(1, rules.linear(Math.max(0, color[k] ?? 0)) * level))));

function matte({ draw }: Tools, [x, y, z]: Vector3, color: Color, intensity: number, around: number) {
  const steps = 40, side = z < 0 ? -1 : 1, flat = Math.max(1e-9, Math.hypot(x, y)), depth = Math.abs(z);
  const [ux, uy] = Math.hypot(x, y) > 1e-9 ? [side * x / flat, -side * y / flat] : [1, 0], turn = Math.atan2(uy, ux) / radians;
  const at = (along: number, across: number) => gp.point([middle + ball * (along * ux - across * uy), middle + ball * (along * uy + across * ux)]);
  const level = (step: number) => (Math.max(0, step - 1) / (steps - 1)) ** 2, paint = (step: number) => ({ fill: rgb(color, intensity * (around + (1 - around) * level(step + 0.5))) });
  draw.circle(middle, middle, ball, paint(side > 0 ? 0 : steps - 1));
  for (let i = 1; i < steps; i++) {
    const step = side > 0 ? i : steps - i, out = side * level(step), size = Math.sqrt(1 - out * out);
    const tone = paint(side > 0 ? step : step - 1), arc = `A${gp.point([ball * size * depth, ball * size])} ${gp.round(turn)} `;
    const hidden = -out * depth / (size * flat);
    if (hidden >= 1) draw.circle(middle, middle, ball, tone);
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

function dial({ rotation, tilt, color, intensity }: Aimed, fixed: boolean, round: boolean) {
  const ahead: Vector3 | null = round ? [0, 0, 1] : null, seen = rotation !== null && tilt !== null ? lightFrom(rotation, tilt) : ahead, { amber, mint, tint } = instruments;
  const around = instruments.travel("around", round ? 1 : 0);
  const face = instruments.face(dish, dish, p => {
    const { draw } = p;
    draw.circle(middle, middle, middle, { fill: gp.linear("#5d6162", "#ffffff") });
    draw.circle(middle, middle, middle - 1, { fill: gp.linear("#4d5558", "#161c1e") });
    draw.circle(middle, middle, ball + 2, { fill: gp.linear("#060a0b", "#39434600") });
    if (!color || intensity === null || !seen) return draw.circle(middle, middle, ball, { fill: "#3f4a4d" });
    matte(p, seen, color, intensity, around);
    draw.circle(middle, middle, ball + 0.5, { stroke: "#12191b", strokeWidth: 1.8 });
    if (round) return;
    const at = seat(seen), lit = fixed ? mint : amber;
    p.bead(...at, knob, fixed);
    draw.circle(...at, 3.6, { fill: gp.linear(tint(lit, 0.6), lit), shadow: { color: lit + "a0", blur: 5 } });
  });
  return ui.fixed(dish, dish, face.cursor("crosshair").onDrag(!fixed && !round && !!seen && ui.action("aim")));
}

const aimed = {
  rotation: input(number({ unit: "°" }), -20, "The compass direction the light comes from, in degrees."),
  tilt: input(number({ unit: "°" }), 50, "How high the light stands, in degrees; 90 is straight above."),
  intensity: input(number({ min: 0, unit: "%" }), 1, "How bright the light is, where 1 is normal."),
  color: input(color(), [1, 1, 1], "The color of the light."),
  shadows: input(boolean({ names: ["No shadows", "Shadows"] }), true, "Whether things cast shadows in this light."),
  shadowDetail: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 1, "How finely the shadows are drawn; less is coarser and faster."),
};
export function lit(shadows: boolean, aims = true) {
  const { rotation, tilt, shadowDetail, ...always } = aimed;
  return { ...aims && { rotation, tilt }, ...always, ...(shadows || typeOf("shadows") !== undefined) && { shadowDetail } };
}
export const beam = ({ rotation = 0, tilt = 0, intensity, color: [r, g, b], size, shadows, shadowDetail = 1 }: Beam) =>
  ({ toward: lightFrom(rotation, tilt), color: [r, g, b] as const, intensity, size, shadows, detail: shadowDetail });

export function panel(context: Dialed, options: { readonly step?: number } = {}, round = false) {
  const values = instruments.samples(context, keysOf(aimed)) as Aimed;
  const { rotation, tilt } = context.ports;
  return [
    ui.row([
      ui.column([
        ui.number("rotation", { step: 1, height: 32 }),
        ui.number("tilt", { step: 1, min: -90, max: 90, height: 32 }),
        ui.number("intensity", { height: 32 }),
      ], { gap: "joined" }),
      ui.ports(dial(values, rotation.connected || tilt.connected, round), { output: "light" }),
    ]),
    ui.ports(instruments.colorField(context, "color", { width: wide + 8 + dish, alpha: false }), { input: "color" }),
    ui.number("size", options),
    ui.select("shadows"),
    ui.number("shadowDetail"),
  ];
}
