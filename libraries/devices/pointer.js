import { boolean, instruments, number, ui, vector } from "@gemma/core";

const { dim, low, mint } = instruments;
const width = 212, height = 126, edge = 8, field = [width - 2 * edge, height - 2 * edge], screen = [1920, 1080];
const clamp = n => Math.max(-0.5, Math.min(0.5, n));

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2.5 14.5 9l-4.8 1.2L7.2 15Z"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Pointer", description: "Follow the mouse across the window",
  tags: ["mouse", "cursor", "pen", "touch", "position", "click", "hover", "tablet", "input"],
  config: { position: [0, 0] },
  validate: { position: value => Array.isArray(value) && value.length === 2 && value.every(Number.isFinite) },
  outputs: { position: vector(2), size: vector(2), pressure: number(), pressed: boolean() },
  connect({ watch, emit }) {
    watch("Pointer", ([x, y, pressure, ...size]) => emit({ position: [x, y], size, pressure, pressed: pressure > 0 }));
  },
  execute: ({ config, arrived }) => arrived ?? { position: config.position, size: screen, pressure: 0, pressed: false },
  actions: {
    move: ({ x, y }) => ({
      position: [(x - 0.5) * width, (0.5 - y) * height].map((n, i) => Math.round(clamp(n / field[i]) * screen[i])),
    }),
  },
  display({ config, output }) {
    const [x, y] = output("position") ?? config.position, pressed = output("pressed"), pressure = output("pressure");
    const size = output("size") ?? screen;
    const at = [width / 2 + clamp(x / size[0]) * field[0], height / 2 - clamp(y / size[1]) * field[1]];
    const pad = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      p.graticule(edge, edge, width - edge, height - edge, 8, 4);
      p.line(at[0], edge, at[0], height - edge, dim, 1);
      p.line(edge, at[1], width - edge, at[1], dim, 1);
      p.draw.circle(...at, 5 + 4 * (pressure ?? 0), { fill: mint });
    });
    const row = (output, paint) => ui.ports(ui.fixed(width, 26, instruments.face(width, 26, paint)), { output });
    return [
      ui.ports(ui.fixed(width, height, pad.cursor("crosshair").onDrag(ui.action("move"))), { output: "position" }),
      row("size", p => {
        p.well(0, 0, width, 26);
        p.text(width / 2, 17.5, size.map(Math.round).join(" × "), low, 12, "middle");
      }),
      row("pressure", p => {
        p.well(0, 6, width, 14);
        if (pressure) p.draw.rect(4, 10, (width - 8) * pressure, 6, { radius: 3, fill: mint });
      }),
      row("pressed", p => p.lamp(width - 10, 13, pressed, 7)),
    ];
  },
};
