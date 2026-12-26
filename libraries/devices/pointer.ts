import { boolean, instruments, node, output, ui, vector, type Tools, type Vector2, setting } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";

const { dim, low, mint } = instruments;
const width = 212, height = 126, foot = 20, edge = 8, field: Vector2 = [width - 2 * edge, height - 2 * edge], screen: Vector2 = [1920, 1080];

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2.5 14.5 9l-4.8 1.2L7.2 15Z"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Pointer", description: "Follow the mouse or a finger across the window",
  tags: ["mouse", "cursor", "position", "click", "hover", "touch", "finger", "input"],
  settings: { position: setting(vector(2), [0, 0]) },
  outputs: {
    position: output(vector(2), "Where the mouse or finger is, in pixels from the middle of the window, or of the scene on a page."),
    size: output(vector(2), "The width and height of the window, or of the scene on a web page, in pixels."),
    pressed: output(boolean(), "On while the mouse button is held, or a finger is down."),
  },
  connect({ watch, emit }) {
    watch("Pointer", ([x, y, pressed, ...size]: readonly [number, number, boolean, number, number]) => emit({ position: [x, y], size, pressed }));
  },
  inFilm: true,
  execute: ({ config, arrived }) => arrived ?? { position: config.position, size: screen, pressed: false },
  actions: {
    move({ x, y }) {
      const to = (n: number, i: 0 | 1) => Math.round(clamp(n / field[i], -0.5, 0.5) * screen[i]);
      return { position: [to(x - width / 2, 0), to(height / 2 - y, 1)] };
    },
  },
  display({ config, outputs }) {
    const [x, y] = outputs.position ?? config.position, pressed = outputs.pressed;
    const size = outputs.size ?? screen;
    const at: Vector2 = [width / 2 + clamp(x / size[0], -0.5, 0.5) * field[0], height / 2 - clamp(y / size[1], -0.5, 0.5) * field[1]];
    const pad = instruments.face(width, height + foot, p => {
      p.well(0, 0, width, height + foot);
      p.graticule(edge, edge, width - edge, height - edge, 8, 4);
      p.line(at[0], edge, at[0], height - edge, dim, 1);
      p.line(edge, at[1], width - edge, at[1], dim, 1);
      p.draw.circle(...at, pressed ? 9 : 5, { fill: mint });
      ["X", "Y"].forEach((name, i) => {
        p.text(name, edge + 100 * i, height + 13, low, 12, "start");
        p.text(String(Math.round([x, y][i])), edge + 100 * i + 18, height + 13, mint, 12, "start");
      });
    });
    const row = (output: string, paint: (p: Tools) => void) => ui.ports(ui.fixed(width, 26, instruments.face(width, 26, paint)), { output });
    return [
      ui.ports(ui.fixed(width, height + foot, pad.cursor("crosshair").onDrag(ui.action("move"), { follows: true })), { output: "position" }),
      row("size", p => {
        p.well(0, 0, width, 26);
        p.text(size.map(Math.round).join(" × "), width / 2, 17.5, low, 12, "middle");
      }),
      row("pressed", p => p.lamp(pressed, width - 10, 13, 7)),
    ];
  },
});
