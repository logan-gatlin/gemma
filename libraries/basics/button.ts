import { boolean, gp, instruments, node, output, ui, setting } from "@gemma/core";

const size = 124, c = size / 2, collar = c - 7, cap = collar - 9;

function plunger(down: boolean) {
  const { linear } = gp, lift = instruments.travel("pressed", down ? 1 : 7, down ? 85 : 215), top = c - lift;
  return instruments.face(size, size, ({ draw, path }) => {
    draw.circle(c, c, collar, { fill: linear("#383a39", "#111210"), shadow: { y: 2, blur: 2, color: "#10141780" } });
    draw.circle(c, c, collar - 3, { fill: "#0b0c0b", stroke: "#55554a" });
    draw.circle(c, c, cap, { fill: "#810f0b", shadow: { y: lift - 1, blur: lift / 2, color: "#150500b0" } });
    draw.circle(c, top, cap, { fill: linear("#ff7658", "#bf170c"), stroke: "#b81d0a" });
    draw.circle(c, top, cap - 2, { fill: linear("#ff4125", "#e71b0d"), stroke: "#ff5d3c" });
    for (const r of [cap * 0.4, cap * 0.68]) for (const offset of [1, 0]) {
      const arcs = [1, 3, 5].map(third => gp.trail(Array.from({ length: 13 }, (_, i) => {
        const angle = third * Math.PI / 3 - 0.84 + i * 0.14;
        return [c + r * Math.cos(angle), top + offset + r * Math.sin(angle)];
      })));
      path(arcs.join(""), offset ? "#ffab7d64" : "#b8190d80", 1.3);
    }
  });
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path fill="currentColor" stroke="none" d="M2 5.5Q2 2 6 2h6q4 0 4 3.5V7H2Z"/>
    <path d="M6.5 7v5m5-5v5M2 16v-4h14v4Z"/>
  </svg>`,
  accent: "#82bfff",
  name: "Button", description: "True while the button is pressed",
  tags: ["gate", "trigger", "manual", "press", "click", "push"],
  settings: { pressed: setting(boolean(), false) },
  outputs: { pressed: output(boolean(), "On while the button is held down.") },
  execute: ({ config }) => ({ pressed: config.pressed }),
  display({ config }) {
    return [ui.ports(ui.fixed(size, size, plunger(config.pressed).onPress(ui.hold("pressed"))), { output: "pressed" })];
  },
});
