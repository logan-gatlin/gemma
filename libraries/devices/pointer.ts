import { boolean, node, output, vector, read, type Vector2, setting } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { canvas, plate, readout } from "@gemma/ui";

const width = 216, height = 130, edge = 10, w = width - 2 * edge, h = height - 2 * edge, screen: Vector2 = [1920, 1080];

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
  execute({ position }) {
    const at = read("mouse:");
    return at ? { position: [at.x, at.y], size: [at.width, at.height], pressed: at.buttons.includes("Left") } : { position, size: screen, pressed: false };
  },
  display(given, outputs) {
    const [x, y] = outputs.position ?? given.position, [wide, high] = outputs.size ?? screen;
    const cx = width / 2 + clamp(x / wide, -0.5, 0.5) * w, cy = height / 2 - clamp(y / high, -0.5, 0.5) * h;
    const pad = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      for (let i = 0; i <= 8; i++) p.path(`M${edge + w * i / 8} ${edge}v${h}`, { stroke: "faint", opacity: 0.45 });
      for (let i = 0; i <= 4; i++) p.path(`M${edge} ${edge + h * i / 4}h${w}`, { stroke: "faint", opacity: 0.45 });
      p.path(`M${cx} ${edge}v${h}M${edge} ${cy}h${w}`, { stroke: "cable", opacity: 0.65 });
      p.circle(cx, cy, outputs.pressed ? 8 : 6, "cable");
    }).cursor("crosshair").onDrag({
      position: ({ x, y }) => [Math.round(clamp((x - width / 2) / w, -0.5, 0.5) * screen[0]), Math.round(clamp((height / 2 - y) / h, -0.5, 0.5) * screen[1])],
    }, { follows: true });
    return plate(pad, canvas(width, 34, p => {
      p.rect(0, 0, width, 34, "glass");
      [x, y].forEach((value, i) => {
        const left = i * width / 2;
        p.show("XY"[i], left + 8, 0, 16, 34, { color: "quiet" });
        p.show(value, left + 26, 0, width / 2 - 36, 34, { size: 17, align: "end" });
      });
    }).ports({ output: "position" }),
    readout(`${wide} × ${high}`, { align: "center" }).ports({ output: "size" }),
    canvas(width, 28, p => p.show(outputs.pressed ?? false, width - 28, 0, 28, 28)).ports({ output: "pressed" }));
  },
});
