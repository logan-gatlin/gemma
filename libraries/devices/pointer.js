import { boolean, instruments, number, ui, vector } from "@gemma/core";

const { amber, dim, mint } = instruments;
const width = 212, height = 126, edge = 8;
const clamp = n => Math.max(0, Math.min(1, n));

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2.5 14.5 9l-4.8 1.2L7.2 15Z"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Pointer", description: "Follow the mouse across the window",
  tags: ["mouse", "cursor", "pen", "touch", "position", "click", "hover", "tablet", "input"],
  config: { position: [0.5, 0.5] },
  validate: { position: value => Array.isArray(value) && value.length === 2 && value.every(n => n >= 0 && n <= 1) },
  outputs: { position: vector(2), pressure: number(), pressed: boolean() },
  connect({ watch, emit }) {
    watch("Pointer", ([x, y, pressure]) => emit({ position: [x, y], pressure, pressed: pressure > 0 }));
  },
  execute: ({ config, arrived }) => arrived ?? { position: config.position, pressure: 0, pressed: false },
  actions: {
    move: ({ x, y }) => ({
      position: [(x * width - edge) / (width - 2 * edge), (y * height - edge) / (height - 2 * edge)].map(clamp),
    }),
  },
  display({ config, output }) {
    const [x, y] = output("position") ?? config.position, pressed = output("pressed"), pressure = output("pressure");
    const at = [edge + x * (width - 2 * edge), edge + y * (height - 2 * edge)];
    const pad = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      p.graticule(edge, edge, width - edge, height - edge, 8, 4);
      p.line(at[0], edge, at[0], height - edge, dim, 1);
      p.line(edge, at[1], width - edge, at[1], dim, 1);
      p.draw.circle(...at, 5 + 4 * (pressure ?? 0), { fill: pressed ? amber : mint });
    });
    const row = (output, paint) => ui.ports(ui.fixed(width, 26, instruments.face(width, 26, paint)), { output });
    return [
      ui.ports(ui.fixed(width, height, pad.cursor("crosshair").onDrag(ui.action("move"))), { output: "position" }),
      row("pressure", p => {
        p.well(0, 6, width, 14);
        if (pressure) p.draw.rect(4, 10, (width - 8) * pressure, 6, { radius: 3, fill: amber });
      }),
      row("pressed", p => p.lamp(width - 10, 13, pressed, 7, amber)),
    ];
  },
};
