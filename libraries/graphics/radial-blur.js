import { gp, input, instruments, number, texture, ui, vector } from "@gemma/core";
import { grip, pin } from "./board.js";
import { polar, slack } from "./ring.js";
import { smearer } from "./smear.js";

const { abs, atan2, cos, hypot, log, max, min, PI, round, sin } = Math;
const swirl = smearer(`fn moved(at: vec2f, t: f32) -> vec2f {
  let angle = t * settings.spin;
  let p = (at - settings.center) * exp(t * settings.zoom);
  return settings.center + vec2f(p.x * cos(angle) + p.y * sin(angle), p.y * cos(angle) - p.x * sin(angle));
}
`);
const face = { width: 266, height: 166 }, rim = 5, rest = 44;
const scaleOf = ({ width, height }) => min((face.width - 2 * rim) / width, (face.height - 2 * rim) / height);

function stage(image, center, spin, zoom) {
  const scale = scaleOf(image.texture), point = [face.width / 2 + center[0] * scale, face.height / 2 - center[1] * scale];
  const middle = point.map((n, i) => max(9, min([face.width, face.height][i] - 9, n))), side = middle[0] > face.width * 0.62 ? -1 : 1;
  const at = (angle, reach) => [middle[0] + side * reach * cos(angle), middle[1] - side * reach * sin(angle)];
  const long = rest * (1 + max(0, zoom)), angle = spin * PI / 180;
  return { scale, middle, side, at, long, angle, start: at(0, rest), knob: at(angle, long) };
}

export default {
  name: "Radial Blur",
  description: "Smear a picture around a point, spinning or zooming",
  tags: ["spin blur", "zoom blur", "rotate", "rotation", "circular blur", "wheel", "swirl", "turn", "warp speed", "crash zoom", "rays", "cc radial blur"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="1.7" fill="currentColor" stroke="none"/><path d="M4.8 9A4.2 4.2 0 0 1 9 4.8M13.2 9A4.2 4.2 0 0 1 9 13.2" stroke-opacity=".6"/><path d="M9 1.6A7.4 7.4 0 0 1 16.4 9M9 16.4A7.4 7.4 0 0 1 1.6 9"/>
  </svg>`,
  inputs: { image: texture(), center: input(vector(2), [0, 0]), spin: input(number(), 15), zoom: input(number(), 0) },
  outputs: { image: texture() },
  pixels: ["image"],
  execute({ inputs: { image, center, spin, zoom } }) {
    if ([image, center, spin, zoom].includes(null)) return null;
    const { width, height } = image.texture, angle = spin * PI / 180, grown = log(1 + max(0, zoom));
    const far = hypot(width / 2 + abs(center[0]), height / 2 + abs(center[1]));
    return { image: swirl(image, far * hypot(angle, grown), { center: [width / 2 + center[0], height / 2 - center[1]], spin: angle, zoom: grown }) };
  },
  actions: {
    move({ start, inputs, shift, dx, dy }) {
      if (!inputs.image || !dx && !dy) return {};
      const scale = scaleOf(inputs.image.texture), moved = [dx * 26, -dy * 26];
      const center = start.center.map((n, i) => {
        const next = n + moved[i] / scale * (shift ? 0.1 : 1);
        return moved[i] ? !shift && abs(next) * scale < 4 ? 0 : round(next) : n;
      });
      return { center };
    },
    pull({ start, inputs, connected, shift, dx, dy }) {
      if (!inputs.image || !dx && !dy) return {};
      const { center, spin, zoom } = { ...start, ...Object.fromEntries(connected.map(key => [key, inputs[key]])) };
      const { side, long, angle } = stage(inputs.image, center, spin, zoom), by = 26 * (shift ? 0.1 : 1);
      const old = [long * cos(angle), long * sin(angle)], way = polar(old, [old[0] + side * dx * by, old[1] - side * dy * by]);
      const next = spin + way.angle * 180 / PI, grown = zoom + way.grown / rest;
      return {
        ...!connected.includes("spin") && { spin: !shift && abs(next) < 3 ? 0 : round(next) },
        ...!connected.includes("zoom") && { zoom: !shift && grown < 0.06 ? 0 : max(0, round(100 * grown) / 100) },
      };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value, [center, spin, zoom] = ["center", "spin", "zoom"].map(key => instruments.sample(context, key));
    const shown = image && ![center, spin, zoom].includes(null) && stage(image, center, spin, zoom), { amber, ivory } = instruments;
    const still = ports.center.connected, locked = ports.spin.connected && ports.zoom.connected;
    const handle = shown ? {
      paint(p) {
        const { middle, side, at, long, angle, start, knob } = shown, turns = min(2 * PI, abs(angle)), way = angle < 0 ? -1 : 1, count = max(2, round(turns * 12));
        const arc = turns > 0.02 ? gp.trail(Array.from({ length: count + 1 }, (_, i) => at(way * turns * i / count, long))) : "";
        const spoke = `M${at(0, 0).join(" ")}L${start.join(" ")}`, arm = `M${at(0, 0).join(" ")}L${knob.join(" ")}`, color = locked ? ivory : amber;
        for (const [line, tint, wide] of [[spoke, ivory + "90", 1.2], [arc, color, 2], [arm, color, 2]]) if (line) {
          p.path(line, slack, wide + 2.6);
          p.path(line, tint, wide);
        }
        if (!locked) {
          const out = atan2(-side * sin(angle), side * cos(angle));
          const free = [...ports.zoom.connected ? [] : [out], ...ports.spin.connected ? [] : [out + PI / 2, out - PI / 2]];
          for (const angle of free) p.head([knob[0] + 9 * cos(angle), knob[1] + 9 * sin(angle)], angle, amber);
        }
        pin(p, middle, { r: 6, locked: still, cross: true });
        pin(p, knob, { locked, dot: amber });
      },
      grips: [...still ? [] : [grip(shown.middle, "move", 13)], ...locked ? [] : [grip(shown.knob, "pull", 13)]],
    } : {};
    return [
      ui.ports(instruments.picturePanel(output("image"), { ...face, ...handle }), { input: "image", output: "image" }),
      ui.vector("center", ["X", "Y"], { unit: "px", step: 1 }),
      ui.number("spin", { unit: "°", step: 1 }),
      ui.number("zoom", { format: "percentage", min: 0 }),
    ];
  },
};
