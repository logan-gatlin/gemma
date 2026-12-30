import { gp } from "@gemma/core";
import { canvas, plate, travel, type Tint } from "@gemma/ui";

const size = 120, c = size / 2, length = 57, ball = 17, radius = 10, seat = 2;
const joint = Math.sqrt(ball * ball - radius * radius), opening = Math.sqrt(ball * ball - seat * seat);

function lever(on: boolean) {
  const tilt = travel("on", on ? -1 : 1) * Math.PI / 4;
  const rise = Math.cos(tilt), run = Math.sin(tilt), axis = (s: number) => c + s * run;
  const root = axis(joint), end = axis(length), ry = radius * rise;
  const top = Math.min(root, end) - ry, height = Math.abs(end - root) + 2 * ry;
  return canvas(size, size, p => {
    const disc = (radius: number, fill: Tint) => p.circle(c, c, radius, { fill });
    const octagon = (r: number, dy: number, fill: string) => p.path(gp.trail(Array.from({ length: 8 }, (_, i) => {
      const angle = (2 * i + 1) * Math.PI / 8;
      return [c + r * Math.cos(angle), c + dy + r * Math.sin(angle)];
    }), true), { fill });
    p.circle(c, c, 38, { fill: "#20282b", lift: 4 });
    octagon(45, 3, "#444c50");
    octagon(45, 0, "#828c90");
    octagon(44, -1, "#fbfcf8");
    octagon(42, 0, "#b9c1c3");
    disc(30, ["#737e82", "#f9faf6"]);
    disc(27, "#121a1c");
    p.circle(c, c, 25.5, { fill: on ? ["#16c63c", "#70ff83"] : ["#192a29", "#425754"], glow: on ? 5 : 0 });
    disc(21, ["#f7faf7", "#4b575b", 135]);
    disc(20, ["#cbd1d1", "#839093", 135]);
    disc(opening + 1, ["#596569", "#f3f6f3", 135]);
    disc(opening, ["#a8b3b6", "#1c2428", 135]);
    p.circle(c - ball * 0.32, c - ball * 0.26, 4, { fill: "#ffffff52", glow: 4 });
    p.circle(c, c, opening, { stroke: "#10171a60", width: 1.5 });

    p.rect(c - radius, top, 2 * radius, height, { radius: radius - 1, fill: ["#718186", "#273337", 90], lift: 4 * rise });
    p.rect(c - radius + 1, top + 0.5, 2 * radius - 2, height - 1, { radius: radius - 2, fill: ["#f5f9f9", "#405054", 90] });
    if (Math.abs(end - root) > 0.01) p.path([[c - 5, root], [c - 5, end]], { stroke: "#ffffffcb", width: 2 });
    p.rect(c - radius, top, 2 * radius, height, { radius: radius - 1, fill: ["#14222668", "#14222600", tilt < 0 ? 0 : 180] });

    const rim = (r: number, y: number, fill: string) => {
      const arc = `a${r} ${r * rise} 0 0 1 `;
      p.path(`M${c - r} ${y}${arc}${2 * r} 0${arc}${-2 * r} 0Z`, { fill });
    };
    rim(radius, end, "#566063");
    rim(radius - 0.8, end - 0.4, "#fcfffe");
    rim(radius - 1.2, end + 0.15, tilt < 0 ? "#ccd4d4" : "#a3afb3");
    p.circle(c - 2, end - 1, 3, { fill: "#ffffff36", glow: 3 });
  });
}

type Result = {
  /** Whether the switch is on. */
  on: boolean | null;
};

export default class Toggle {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6 3 2 7v6l4 4h6l4-4V7l-4-4"/>
      <path d="M6 8a3.6 3.6 0 1 0 6 0"/>
      <path d="M9 2v8" stroke-width="3"/>
    </svg>`,
    accent: "#82bfff",
    name: "Toggle",
    description: "Switch between true and false", tags: ["logic", "toggle", "switch", "on off", "flip", "checkbox", "flip-flop"],
  };
  on = false;

  execute(): Result[] {
    return [{ on: this.on }];
  }

  display() {
    const { on } = this;
    let latched: boolean | undefined;
    return plate(lever(on).onDrag(({ dy, held }) => {
      if (Math.abs(dy) >= 12) latched = dy < 0;
      if (latched !== undefined || !held) return { on: latched ?? !on };
    }).cursor("ns-resize").ports({ output: "on" }));
  }
}
