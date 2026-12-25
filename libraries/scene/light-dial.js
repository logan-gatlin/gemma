import { boolean, color, gp, input, instruments, light as rules, number, ui } from "@gemma/core";
import { lightFrom } from "./shapes.js";

const dish = 98, wide = 134, middle = dish / 2, knob = 7, ball = 32, ring = middle - 1 - knob - ball, behind = 75;
const radians = Math.PI / 180;

function seat([x, y, z]) {
  const flat = Math.hypot(x, y), past = Math.min(1, (Math.acos(Math.max(-1, Math.min(1, z))) / radians - 90) / behind);
  const reach = z < 0 ? ball + ring * past : ball * flat;
  return flat > 1e-9 ? [middle + x / flat * reach, middle - y / flat * reach] : [middle, middle - reach];
}

const driven = connected => connected.includes("rotation") || connected.includes("tilt");

function aim({ config, connected, x, y, turned }) {
  if (driven(connected)) return {};
  const px = x - middle, py = middle - y, reach = Math.hypot(px, py);
  const away = reach <= ball ? Math.asin(reach / ball) : (90 + behind * Math.min(1, (reach - ball) / ring)) * radians;
  const side = reach && Math.sin(away) / reach;
  const toward = [px * side, py * side, Math.cos(away)];
  const tilt = turned(Math.asin(Math.max(-1, Math.min(1, toward[1]))) / radians, 0);
  return { tilt, rotation: Math.abs(tilt) === 90 ? config.rotation : turned(Math.atan2(toward[0], toward[2]) / radians, config.rotation) };
}

const rgb = (color, level) => gp.hex(color.slice(0, 3).map(n => rules.display(Math.min(1, rules.linear(Math.max(0, n)) * level))));

function matte({ draw }, [x, y, z], color, intensity) {
  const steps = 40, side = z < 0 ? -1 : 1, flat = Math.max(1e-9, Math.hypot(x, y)), depth = Math.abs(z);
  const [ux, uy] = Math.hypot(x, y) > 1e-9 ? [side * x / flat, -side * y / flat] : [1, 0], turn = Math.atan2(uy, ux) / radians;
  const at = (along, across) => gp.point([middle + ball * (along * ux - across * uy), middle + ball * (along * uy + across * ux)]);
  const level = step => (Math.max(0, step - 1) / (steps - 1)) ** 2, paint = step => ({ fill: rgb(color, intensity * level(step + 0.5)) });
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

function bead(p, [x, y], fixed) {
  const { draw } = p, { amber, mint, tint } = instruments, color = fixed ? mint : amber;
  draw.circle(x, y, knob, {
    fill: fixed ? gp.linear("#c5cbcc", "#687477") : gp.linear("#596164", "#14191b"),
    stroke: fixed ? "#5a666a" : "#0c1012", strokeWidth: 0.8, shadow: p.cast(1.8),
  });
  draw.circle(x, y, 3.8, { fill: gp.linear(tint(color, 0.6), color), shadow: { color: color + "a0", blur: 5 } });
}

function dial({ rotation, tilt, color, intensity }, fixed) {
  const seen = rotation !== null && tilt !== null && lightFrom(rotation, tilt);
  const face = instruments.face(dish, dish, p => {
    const { draw } = p;
    draw.circle(middle, middle, middle, { fill: gp.linear("#5d6162", "#ffffff") });
    draw.circle(middle, middle, middle - 1, { fill: gp.linear("#4d5558", "#161c1e") });
    draw.circle(middle, middle, ball + 2, { fill: gp.linear("#060a0b", "#39434600") });
    if (!color || intensity === null || !seen) return draw.circle(middle, middle, ball, { fill: "#3f4a4d" });
    matte(p, seen, color, intensity);
    draw.circle(middle, middle, ball + 0.5, { stroke: "#12191b", strokeWidth: 1.8 });
    bead(p, seat(seen), fixed);
  });
  if (fixed || !seen) face.cursor("OperationNotAllowed").onPress(ui.action("aim"));
  else face.cursor("grab").onDrag(ui.action("aim"));
  return ui.fixed(dish, dish, face);
}

export const aimed = {
  rotation: input(number(), -20, "The compass direction the light comes from, in degrees."),
  tilt: input(number(), 50, "How high the light stands, in degrees; 90 is straight above."),
  intensity: input(number(), 1, "How bright the light is, where 1 is normal."),
  color: input(color(), [1, 1, 1], "The color of the light."),
  shadows: input(boolean(), true, "Whether things cast shadows in this light."),
};
export const actions = { aim };
export const beam = ({ rotation, tilt, intensity, color, size, shadows }) =>
  ({ toward: lightFrom(rotation, tilt), color: color.slice(0, 3), intensity: Math.max(0, intensity), size: Math.max(0, size), shadows });

export function panel(context, unit) {
  const values = Object.fromEntries(Object.keys(aimed).map(key => [key, instruments.sample(context, key)]));
  const { rotation, tilt } = context.ports;
  return [
    ui.row([
      ui.column([
        ui.number("rotation", { unit: "°", step: 1, height: 32 }),
        ui.number("tilt", { unit: "°", step: 1, min: -90, max: 90, height: 32 }),
        ui.number("intensity", { format: "percentage", min: 0, height: 32 }),
      ], { gap: "joined" }),
      ui.ports(dial(values, rotation.connected || tilt.connected), { output: "light" }),
    ]),
    ui.ports(instruments.colorField(context, "color", { width: wide + 8 + dish, alpha: false }), { input: "color" }),
    ui.number("size", { ...unit, min: 0 }),
    ui.select("shadows", { labels: ["No shadows", "Shadows"] }),
  ];
}
