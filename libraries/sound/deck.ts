import { gp, type Pull, type Vector2 } from "@gemma/core";
import { clamp, wrapped } from "@gemma/core/internal.ts";
import { canvas, moved, travel } from "@gemma/ui";
import { fastest, slowest } from "./pulse.ts";

const { PI, atan2, cos, min, round, sin } = Math;
const width = 236, height = 196, x = 96, y = 98, rim = 94, vinyl = 82, label = 29, lamp = 0.375 * 2 * PI, dots = 60, steps = 8;
const pivot: Vector2 = [213, 28], reach = 120, parked = 1.66, playing = 2.14;

const from = ([x, y]: Vector2, angle: number, radius: number, across = 0): Vector2 => [x + radius * cos(angle) - across * sin(angle), y + radius * sin(angle) + across * cos(angle)];
const place = (angle: number, radius: number, across = 0) => from([x, y], angle, radius, across);
const block = (middle: Vector2, angle: number, a: number, b: number, half: number) =>
  gp.trail([from(middle, angle, a, -half), from(middle, angle, b, -half), from(middle, angle, b, half), from(middle, angle, a, half)], true);

function nudge(shift: number) {
  return ({ from, dx, dy }: Pull) => {
    if (!dx && !dy) return shift;
    const a: Vector2 = [from.x - x, from.y - y], b: Vector2 = [a[0] + dx, a[1] + dy];
    const angle = atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
    return wrapped(moved(shift, angle * rim, 2 / PI / rim, { stops: [-1, -0.5, 0, 0.5, 1] }) + 0.5, 1) - 0.5;
  };
}

export function deck(sounding: boolean, shift: number, turned: number | null, sure: number) {
  return canvas(width, height, p => {
    const beats = turned ?? shift, angle = lamp + beats * PI / 2, light = turned === null ? min(1, 5 * sure) * 0.6 : (1 - wrapped(beats, 1)) ** 1.5;
    p.circle(x, y, rim, { fill: "steel", lift: 2.4, cursor: "grab", onDrag: by => ({ shift: nudge(shift)(by) }), onRightPress: { shift: 0 } });
    p.circle(x, y, rim - 1.6, ["#4d5659", "#9aa5a7"]);
    const rows = Array.from({ length: steps + 1 }, () => "");
    for (let i = 0; i < dots; i++) {
      const away = min(i, dots - i) / (dots / 2), [cx, cy] = place(lamp + 2 * PI * i / dots, rim - 6);
      rows[round(steps * clamp((1.3 * sure - away) / 0.3))] += `M${cx.toFixed(1)} ${cy.toFixed(1)}h.01`;
    }
    rows.forEach((d, i) => {
      const lit = light * i / steps;
      if (d) p.path(d, { stroke: gp.blend("#2a3133", "#ff7a42", lit), width: 4.4, glow: 5 * lit });
    });
    p.circle(x, y, vinyl, ["#23282a", "#101314"]);
    for (const r of [76, 66, 55, 44]) p.circle(x, y, r, { stroke: "#ffffff12" });
    for (const side of [-0.9, 2.24]) p.path(`${gp.trail([place(side - 0.16, 33), place(side - 0.16, 79)])}A79 79 0 0 1 ${gp.point(place(side + 0.16, 79))}L${gp.point(place(side + 0.16, 33))}Z`, { fill: "#ffffff0e" });
    p.path([0, 1, 2, 3].map(i => block([x, y], angle + i * PI / 2, vinyl - 14, vinyl - 1, 2.4)).join(""), { fill: "#f3ecd8" });
    p.circle(x, y, label, ["#f5b26e", "#d9823c"]);
    p.circle(x, y, label - 5, { stroke: "#7a431855" });
    p.circle(x, y, 4, "screw");
    p.circle(17, 179, 13, { fill: "steel", lift: 2 });
    p.circle(17, 179, 8.5, { fill: gp.blend("#3a2620", "#ff7a42", light), glow: 9 * light });
    p.circle(14, 176, 2.6, { fill: "#ffffff40" });
    const arm = travel("arm", sounding ? playing : parked, 300);
    p.circle(...pivot, 20, { fill: "steel", lift: 1.6 });
    p.path([from(pivot, arm, -15), from(pivot, arm, reach - 14)], { stroke: "#dfe5e6", width: 4.6, lift: 4 });
    p.path([from(pivot, arm, 0, 1.1), from(pivot, arm, reach - 14, 1.1)], { stroke: "#8f9a9d", width: 1.2 });
    p.path(block(pivot, arm, reach - 18, reach + 4, 6), { fill: ["#6c787c", "#3b4548"], lift: 4 });
    p.path(block(pivot, arm, reach + 1, reach + 4, 6), { fill: "#f0a35e" });
    p.path(block(pivot, arm, -24, -11, 8), { fill: ["#4a5356", "#1f2527"], lift: 3 });
    p.circle(...pivot, 9, "steel");
    p.circle(...pivot, 4, "screw");
  }).ports({ input: "sound", at: 0.5 }).ports({ output: "beat", at: 0.5 });
}

export function speed(tempo: number | null) {
  return canvas(width, 44, p => {
    p.show(tempo, 0, 0, 144, 44, { fill: "glass", unit: "BPM", size: 24 });
    for (const [i, [name, by]] of ([["÷2", 0.5], ["×2", 2]] as const).entries()) {
      const next = tempo === null ? 0 : tempo * by;
      p.show(name, 152 + 43 * i, 0, 41, 44, { fill: "key", size: 17, onPress: next >= slowest && next <= fastest && { told: next } });
    }
  }).ports({ output: "tempo" });
}
