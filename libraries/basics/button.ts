import { soon } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";

const size = 124, c = size / 2, collar = c - 7, cap = collar - 9;

function plunger(down: boolean) {
  const lift = travel("pressed", down ? 1 : 7, down ? 85 : 215), top = c - lift;
  return canvas(size, size, p => {
    p.circle(c, c, collar, { fill: ["#383a39", "#111210"], lift: 2 });
    p.circle(c, c, collar - 3, { fill: "#0b0c0b", stroke: "#55554a" });
    p.circle(c, c, cap, { fill: "#810f0b", lift: lift / 2 });
    p.circle(c, top, cap, { fill: ["#ff7658", "#bf170c"], stroke: "#b81d0a" });
    p.circle(c, top, cap - 2, { fill: ["#ff4125", "#e71b0d"], stroke: "#ff5d3c" });
    for (const r of [cap * 0.4, cap * 0.68]) for (const offset of [1, 0]) {
      const point = (angle: number) => `${c + r * Math.cos(angle)} ${top + offset + r * Math.sin(angle)}`;
      const arcs = [1, 3, 5].map(third => third * Math.PI / 3).map(a => `M${point(a - 0.84)}A${r} ${r} 0 0 1 ${point(a + 0.84)}`);
      p.path(arcs.join(""), { stroke: offset ? "#ffab7d64" : "#b8190d80", width: 1.3 });
    }
  });
}

type Result = {
  /** On while the button is held down. */
  pressed: boolean | null;
};

export default class Button {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path fill="currentColor" stroke="none" d="M2 5.5Q2 2 6 2h6q4 0 4 3.5V7H2Z"/>
      <path d="M6.5 7v5m5-5v5M2 16v-4h14v4Z"/>
    </svg>`,
    accent: "#82bfff",
    name: "Button",
    description: "True while the button is pressed",
    tags: ["gate", "trigger", "manual", "press", "click", "push"],
  };

  held = false;
  pending = false;

  execute(): Result[] {
    const pressed = this.held || this.pending;
    this.pending = false;
    if (pressed && !this.held) soon();
    return [{ pressed }];
  }

  display() {
    return plate(plunger(this.held).onDrag(({ held }) => {
      if (held && !this.held) this.pending = true;
      this.held = held;
    }).cursor("pointer").ports({ output: "pressed" }));
  }
}
