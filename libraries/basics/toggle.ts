import { boolean, gp, instruments, node, output, ui, type Paint, setting } from "@gemma/core";

const size = 120, c = size / 2, length = 57, ball = 17, radius = 10, seat = 2;
const joint = Math.sqrt(ball * ball - radius * radius), opening = Math.sqrt(ball * ball - seat * seat);

function lever(on: boolean) {
  const { linear } = gp, tilt = instruments.travel("on", on ? -1 : 1) * Math.PI / 4;
  const rise = Math.cos(tilt), run = Math.sin(tilt), axis = (s: number) => c + s * run;
  const root = axis(joint), end = axis(length), ry = radius * rise;
  const top = Math.min(root, end) - ry, height = Math.abs(end - root) + 2 * ry;
  return instruments.face(size, size, ({ draw, line }) => {
    const disc = (radius: number, fill: Paint) => draw.circle(c, c, radius, { fill });
    const octagon = (r: number, dy: number, fill: string) => draw.path(gp.trail(Array.from({ length: 8 }, (_, i) => {
      const angle = (2 * i + 1) * Math.PI / 8;
      return [c + r * Math.cos(angle), c + dy + r * Math.sin(angle)];
    }), true), { fill });
    draw.circle(c, c, 38, { fill: instruments.ink, shadow: { y: 4, blur: 6, color: "#12181b91" } });
    octagon(45, 3, "#444c50");
    octagon(45, 0, "#828c90");
    octagon(44, -1, "#fbfcf8");
    octagon(42, 0, "#b9c1c3");
    disc(30, linear("#737e82", "#f9faf6"));
    disc(27, "#121a1c");
    draw.circle(c, c, 25.5, {
      fill: on ? linear("#16c63c", "#70ff83") : linear("#192a29", "#425754"),
      ...instruments.glow("ring", on, "#32ef50", 6, 0.53),
    });
    disc(21, linear("#f7faf7", "#4b575b", 135));
    disc(20, linear("#cbd1d1", "#839093", 135));
    disc(opening + 1, linear("#596569", "#f3f6f3", 135));

    const dx = 0.16, dy = 0.13;
    disc(opening, linear("#a8b3b6", "#1c2428", 135));
    draw.circle(c - ball * dx * 2, c - ball * dy * 2, 6, { shadow: { blur: 4.5, color: "#ffffffef" } });
    for (const width of [1.6, 1.2, 0.8, 0.4]) draw.circle(c, c, opening, { stroke: "#10171a2e", strokeWidth: width });
    for (let i = 0; i <= 8; i++) {
      const s = joint + (length - joint) * i / 8, z = s * rise;
      draw.circle(c + z * dx, axis(s) + z * dy, ry, { shadow: { blur: 1 + z * 0.06, color: "#08101450" } });
    }

    draw.rect(c - radius, top, 2 * radius, height, { radius: radius - 1, fill: linear("#718186", "#273337", 90) });
    draw.rect(c - radius + 1, top + 0.5, 2 * radius - 2, height - 1, { radius: radius - 2, fill: linear("#f5f9f9", "#405054", 90) });
    if (Math.abs(end - root) > 0.01) line(c - 5, root, c - 5, end, "#ffffffcb", 2);
    draw.rect(c - radius, top, 2 * radius, height, {
      radius: radius - 1, fill: linear("#14222668", "#14222600", tilt < 0 ? 0 : 180),
    });

    const rim = (r: number, y: number, fill: string) => {
      const arc = `a${r} ${r * rise} 0 0 1 `;
      draw.path(`M${c - r} ${y}${arc}${2 * r} 0${arc}${-2 * r} 0Z`, { fill });
    };
    rim(radius, end, "#566063");
    rim(radius - 0.8, end - 0.4, "#fcfffe");
    rim(radius - 1.2, end + 0.15, tilt < 0 ? "#ccd4d4" : "#a3afb3");
    draw.circle(c - 2, end - 1, 4, { shadow: { blur: 3, color: "#ffffffab" } });
  });
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 3 2 7v6l4 4h6l4-4V7l-4-4"/>
    <path d="M6 8a3.6 3.6 0 1 0 6 0"/>
    <path d="M9 2v8" stroke-width="3"/>
  </svg>`,
  accent: "#82bfff",
  name: "Toggle",
  settings: { on: setting(boolean(), false) },
  outputs: { on: output(boolean(), "Whether the switch is on.") },
  execute: ({ config }) => ({ on: config.on }),
  display({ config }) {
    return [ui.ports(ui.fixed(size, size, lever(config.on).onDrag(ui.flick("on"))), { output: "on" })];
  },
  description: "Switch between true and false", tags: ["logic", "toggle", "switch", "on off", "flip", "checkbox", "flip-flop"],
});
