import { boolean, clamp, instruments, ui, vector } from "@gemma/core";

const { dim, low, mint } = instruments;
const width = 212, height = 126, foot = 20, edge = 8, field = [width - 2 * edge, height - 2 * edge], screen = [1920, 1080];

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2.5 14.5 9l-4.8 1.2L7.2 15Z"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Pointer", description: "Follow the mouse across the window",
  tags: ["mouse", "cursor", "position", "click", "hover", "input"],
  config: { position: [0, 0] },
  validate: { position: value => Array.isArray(value) && value.length === 2 && value.every(Number.isFinite) },
  outputs: {
    position: [vector(2), "Where the mouse is, in pixels from the middle of the window."],
    windowSize: [vector(2), "The width and height of the window, in pixels."],
    pressed: [boolean(), "On while the mouse button is held."],
  },
  connect({ watch, emit }) {
    watch("Pointer", ([x, y, pressed, ...windowSize]) => emit({ position: [x, y], windowSize, pressed }));
  },
  execute: ({ config, arrived }) => arrived ?? { position: config.position, windowSize: screen, pressed: false },
  actions: {
    move: ({ x, y }) => ({
      position: [x - width / 2, height / 2 - y].map((n, i) => Math.round(clamp(n / field[i], -0.5, 0.5) * screen[i])),
    }),
  },
  display({ config, output }) {
    const [x, y] = output("position") ?? config.position, pressed = output("pressed");
    const size = output("windowSize") ?? screen;
    const at = [width / 2 + clamp(x / size[0], -0.5, 0.5) * field[0], height / 2 - clamp(y / size[1], -0.5, 0.5) * field[1]];
    const pad = instruments.face(width, height + foot, p => {
      p.well(0, 0, width, height + foot);
      p.graticule(edge, edge, width - edge, height - edge, 8, 4);
      p.line(at[0], edge, at[0], height - edge, dim, 1);
      p.line(edge, at[1], width - edge, at[1], dim, 1);
      p.draw.circle(...at, pressed ? 9 : 5, { fill: mint });
      ["X", "Y"].forEach((name, i) => {
        p.text(edge + 100 * i, height + 13, name, low, 12, "start");
        p.text(edge + 100 * i + 18, height + 13, String(Math.round([x, y][i])), mint, 12, "start");
      });
    });
    const row = (output, paint) => ui.ports(ui.fixed(width, 26, instruments.face(width, 26, paint)), { output });
    return [
      ui.ports(ui.fixed(width, height + foot, pad.cursor("crosshair").onDrag(ui.action("move"), { follows: true })), { output: "position" }),
      row("windowSize", p => {
        p.well(0, 0, width, 26);
        p.text(width / 2, 17.5, size.map(Math.round).join(" × "), low, 12, "middle");
      }),
      row("pressed", p => p.lamp(width - 10, 13, pressed, 7)),
    ];
  },
};
