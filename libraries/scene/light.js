import { choice, gp, input, instruments, number, ui, union, vector } from "@gemma/core";
import { pan } from "@gemma/graphics/board.js";
import { fields, letters } from "./rows.js";
import { display as shown, lightShape, linear, modes } from "./material.js";
import { lightFrom } from "./raster.js";

const dish = 98, wide = 134, axis = (dish + wide - 8) / 3, middle = dish / 2, bead = 7, ball = 32, ring = middle - 1 - bead - ball, turned = 75;
const radians = Math.PI / 180;

function seat([x, y, z]) {
  const flat = Math.hypot(x, y), behind = Math.min(1, (Math.acos(Math.max(-1, Math.min(1, z))) / radians - 90) / turned);
  const reach = z < 0 ? ball + ring * behind : ball * flat;
  return flat > 1e-9 ? [middle + x / flat * reach, middle - y / flat * reach] : [middle, middle - reach];
}

function light({ config, connected, x, y }) {
  if (connected.includes("around") || connected.includes("above")) return {};
  const px = (x - 0.5) * dish, py = (0.5 - y) * dish, reach = Math.hypot(px, py);
  const away = reach <= ball ? Math.asin(reach / ball) : (90 + turned * Math.min(1, (reach - ball) / ring)) * radians;
  const side = reach && Math.sin(away) / reach;
  const toward = [px * side, py * side, Math.cos(away)];
  const above = Math.round(Math.asin(Math.max(-1, Math.min(1, toward[1]))) / radians) + 0;
  if (Math.abs(above) === 90) return { above, around: config.around };
  return { above, around: Math.round(Math.atan2(toward[0], toward[2]) / radians) + 0 };
}

const rgb = (color, level) => "#" + color.slice(0, 3).map(n =>
  Math.round(255 * shown(Math.max(0, Math.min(1, linear(Math.max(0, n)) * level)))).toString(16).padStart(2, "0")).join("");
const round = n => Math.round(n * 100) / 100;

function matte({ draw }, [x, y, z], color, intensity) {
  const steps = 40, side = z < 0 ? -1 : 1, flat = Math.max(1e-9, Math.hypot(x, y)), depth = Math.abs(z);
  const [ux, uy] = Math.hypot(x, y) > 1e-9 ? [side * x / flat, -side * y / flat] : [1, 0], turn = Math.atan2(uy, ux) / radians;
  const at = (along, across) =>
    `${round(middle + ball * (along * ux - across * uy))} ${round(middle + ball * (along * uy + across * ux))}`;
  const level = step => (Math.max(0, step - 1) / (steps - 1)) ** 2, paint = step => ({ fill: rgb(color, intensity * level(step + 0.5)) });
  draw.circle(middle, middle, ball, paint(side > 0 ? 0 : steps - 1));
  for (let i = 1; i < steps; i++) {
    const step = side > 0 ? i : steps - i, out = side * level(step), size = Math.sqrt(1 - out * out);
    const tone = paint(side > 0 ? step : step - 1), arc = `A${round(ball * size * depth)} ${round(ball * size)} ${round(turn)} `;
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

function lamp(p, [x, y], driven) {
  const { draw } = p, { amber, mint, tint } = instruments, color = driven ? mint : amber;
  draw.circle(x, y, bead, {
    fill: driven ? gp.linear("#c5cbcc", "#687477") : gp.linear("#596164", "#14191b"),
    stroke: driven ? "#5a666a" : "#0c1012", strokeWidth: 0.8, shadow: p.cast(1.8),
  });
  draw.circle(x, y, 3.8, { fill: gp.linear(tint(color, 0.6), color), shadow: { color: color + "a0", blur: 5 } });
}

function dial({ around, above, color, intensity }, connected, ambient) {
  const driven = connected.includes("around") || connected.includes("above");
  const seen = around != null && above != null && lightFrom(around, above);
  const face = instruments.face(dish, dish, p => {
    const { draw } = p;
    draw.circle(middle, middle, middle, { fill: gp.linear("#5d6162", "#ffffff") });
    draw.circle(middle, middle, middle - 1, { fill: gp.linear("#4d5558", "#161c1e") });
    draw.circle(middle, middle, ball + 2, { fill: gp.linear("#060a0b", "#39434600") });
    if (!color || intensity == null || (!seen && !ambient)) return draw.circle(middle, middle, ball, { fill: "#3f4a4d" });
    if (ambient) draw.circle(middle, middle, ball, { fill: rgb(color, intensity) });
    else matte(p, seen, color, intensity);
    draw.circle(middle, middle, ball + 0.5, { stroke: "#12191b", strokeWidth: 1.8 });
    if (!ambient) lamp(p, seat(seen), driven);
  });
  if (!ambient) {
    if (driven || !seen) face.cursor("OperationNotAllowed").onPress(ui.action("light"));
    else face.cursor("grab").onDrag(ui.action("light"));
  }
  return ui.fixed(dish, dish, face);
}

export default {
  name: "Light",
  description: "Light a scene with ambient, directional, point or spot lighting and optional shadows",
  tags: ["lighting", "sun", "lamp", "fill", "ambient", "directional", "scene"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="3.6"/><path d="M9 1v2M9 15v2M1 9h2M15 9h2M3 3l1.5 1.5M13.5 13.5 15 15M3 15l1.5-1.5M13.5 4.5 15 3"/>
  </svg>`,
  config: { mode: modes[0], shadows: "Off", position: [0, 3, 3], reach: 4, angle: 55, around: -20, above: 50, intensity: 1, color: [1, 1, 1] },
  validate: { mode: choice(...modes), shadows: choice("Off", "On") },
  inputs({ config, requested = [] }) {
    const local = ["Point", "Spot"].includes(config.mode);
    return {
      ...((local || requested.includes("position")) && { position: input(vector(3), config.position) }),
      ...((local || requested.includes("reach")) && { reach: input(number(), config.reach) }),
      ...((config.mode === "Spot" || requested.includes("angle")) && { angle: input(number(), config.angle) }),
      around: input(number(), config.around), above: input(number(), config.above), intensity: input(number(), config.intensity),
      color: input(union(vector(3), vector(4)), config.color),
    };
  },
  outputs: { light: lightShape },
  labels: { inputs: { angle: "Cone" } },
  execute({ config: { mode, shadows }, inputs: { around, above, color, intensity, position, reach, angle } }) {
    const aimed = mode === "Directional" || mode === "Spot", local = mode === "Spot" || mode === "Point";
    if (!color || intensity == null || (aimed && (around == null || above == null)) ||
        (local && (!position || reach == null)) || (mode === "Spot" && angle == null)) return null;
    return { light: { mode, toward: aimed ? lightFrom(around, above) : [0, 0, 0],
      color: color.slice(0, 3), intensity: Math.max(0, intensity),
      ...(local && { position, reach: Math.max(0, reach) }), ...(mode === "Spot" && { angle: Math.max(1, Math.min(179, angle)) }),
      ...(mode !== "Ambient" && shadows === "On" && { shadows: true }) } };
  },
  actions: { light },
  display(context) {
    const { config, ports } = context, ambient = config.mode === "Ambient" || config.mode === "Point";
    const connected = Object.keys(ports).filter(key => ports[key].connected);
    const values = Object.fromEntries(Object.keys(ports).map(key => [key, instruments.sample(context, key)]));
    const field = (key, options) => {
      const inactive = ambient && key !== "intensity";
      const paint = (p, r) => {
        p.well(0, 0, wide, 32);
        if (r.entry) p.number(r.value, { x: 10, width: wide - 20, size: 14, slots: 1, color: r.color, entry: r.entry });
        else p.text(wide - 10, 21, inactive ? "—" : r.text + r.unit, inactive ? instruments.dim : r.color, 14, "end", wide - 20);
      };
      const face = inactive ? ui.fixed(wide, 32, instruments.face(wide, 32, p => paint(p, {})))
        : instruments.numberFace(context, key, { width: wide, height: 32, inlineEntry: true, ...options }, paint);
      return ui.ports(face, { input: key, role: inactive ? "optional" : "override" });
    };
    return [
      instruments.bank("mode", modes, { labels: ["Sun", "Ambient", "Point", "Spot"] }),
      ...(ports.position ? [ui.column([letters([0, 1, 2], axis), ui.ports(ui.row(fields(context, "position", [0, 1, 2], axis)), { input: "position" })], { gap: "tight" })] : []),
      ...(ports.reach ? [ui.number("reach", { min: 0, step: 0.1 })] : []),
      ...(ports.angle ? [ui.number("angle", { unit: "°", min: 1, max: 179, step: 1 })] : []),
      ui.row([
        ui.column([
          field("around", { unit: "°", step: 1 }),
          field("above", { unit: "°", step: 1, min: -90, max: 90 }),
          field("intensity", { format: "percentage", min: 0 }),
        ], { gap: "joined" }),
        ui.ports(dial(values, connected, ambient), { output: "light" }),
      ]),
      ui.ports(ui.row([
        ui.fixed(wide, 30, instruments.face(wide, 30, p =>
          p.text(wide / 2, 20, values.color ? rgb(values.color, 1).toUpperCase() : "—", instruments.ink, 13))),
        ui.fixed(dish, 30, pan(values.color && [...values.color.slice(0, 3).map(v => Math.min(1, Math.max(0, v))), 1])),
      ]), { input: "color" }),
      ...(config.mode === "Ambient" ? [] : [instruments.bank("shadows", ["Off", "On"], { labels: ["No shadows", "Shadows"] })]),
    ];
  },
};
