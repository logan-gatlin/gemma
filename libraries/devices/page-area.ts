import { gp, instruments, node, number, output, ui, vector, type Align, type Vector2, setting } from "@gemma/core";
import { arrived, clamp, filled } from "@gemma/core/internal.ts";

const { amber, low, mint } = instruments, width = 236, height = 164, edge = 12, bar = 18, most = 32768, center = [width / 2, (height + bar) / 2];
const sides = (key: string) => ui.ports(ui.row(["Width", "Height"].map((label, i) => ui.number(key, { path: [i], label, min: 1, max: most, step: 1 })), { gap: "joined" }), { output: key });
const scaleOf = ({ window: [wide, high] }: { readonly window: Vector2 }) => Math.min((width - 2 * edge) / wide, (height - bar - 2 * edge) / high);

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="1.8" y="2.8" width="14.4" height="12.4" rx="1.6"/><path d="M1.8 6h14.4"/><rect x="5" y="8.4" width="6.4" height="4.2" fill="currentColor"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Page Area", description: "Find how large the scene is on a web page, and where in the window it lies",
  tags: ["web", "website", "html", "browser", "window size", "canvas size", "screen size", "viewport", "resolution", "responsive", "resize", "width", "height", "input"],
  settings: { size: setting(vector(2), [1440, 900]), position: setting(vector(2), [0, 0]), window: setting(vector(2), [1920, 1080]), density: setting(number(), 1) },
  outputs: {
    size: output(vector(2), "The width and height of the scene, in pixels."),
    position: output(vector(2), "Where the middle of the scene is, in pixels from the middle of the window."),
    window: output(vector(2), "The width and height of the window, in pixels."),
    density: output(number(), "How many pixels of the screen make up one pixel of the page."),
  },
  connect({ watch, emit }) {
    watch("Page area", ([wide, high, x, y, across, down, density]: readonly number[]) => emit({ size: [wide, high], position: [x, y], window: [across, down], density }));
  },
  inFilm: true,
  execute: ({ size, position, window, density }) => arrived() ?? { size, position, window, density },
  actions: {
    move: ({ start, dx, dy, moved }) => {
      const unit = 1 / scaleOf(start);
      return { position: [moved(start.position[0], dx, unit, { stops: [0] }), moved(start.position[1], -dy, unit, { stops: [0] })] };
    },
    stretch: ({ start, dx, dy, moved }) => {
      const unit = 2 / scaleOf(start), room = { min: 1, max: most };
      return { size: [Math.round(moved(start.size[0], dx, unit, room)), Math.round(moved(start.size[1], dy, unit, room))] };
    },
  },
  display({ config, outputs }) {
    const { size, position, window } = outputs.size && filled(outputs) ? outputs : config, scale = scaleOf({ window }), [w, h] = window.map(n => n * scale), left = center[0] - w / 2, top = center[1] - h / 2;
    const at = [center[0] + position[0] * scale, center[1] - position[1] * scale], [[from, to], [over, under]] = at.map((n, i) => [-1, 1].map(side => clamp(n + side * size[i] * scale / 2, 4, [width, height][i] - 4)));
    const face = instruments.face(width, height, p => {
      const [x, y] = at.map((n, i) => clamp(n, 8, [width, height][i] - 8)), slim = w < 90, side: readonly [number, Align] = to - x > 62 ? [x + 8, "start"] : width - to > 72 ? [to + 12, "start"] : [x - 8, "end"];
      p.well(0, 0, width, height);
      p.draw.rect(left, top, w, h, { fill: "#2c4345" });
      p.draw.rect(from, over, to - from, under - over, { radius: 2, fill: mint + "30", stroke: mint, strokeWidth: 1.5 });
      p.line(center[0], center[1] - 9, center[0], center[1] + 9, low, 1.5);
      p.line(center[0] - 9, center[1], center[0] + 9, center[1], low, 1.5);
      p.draw.rect(left, top - bar, w, h + bar, { radius: 4, stroke: low });
      p.draw.rect(left, top - bar, w, bar, { radius: 4, fill: "#45595b" });
      for (const i of [0, 1, 2]) p.draw.circle(left + 9 + 8 * i, top - bar / 2, 2.4, { fill: low });
      p.text("Window", slim ? left - 8 : left + 32, top - bar / 2 + 4, low, 12, slim ? "end" : "start");
      p.text("Scene", from + 7, Math.max(over, top) + 15, mint, 12, "start", to - from - 10);
      p.draw.circle(x, y, 3.5, { fill: mint });
      p.text(position.map(Math.round).join(", "), side[0], Math.min(y + 17, height - 8), mint, 12, side[1]);
      p.bead(to, under, 6, false, amber);
    });
    const parts = [
      face, gp.div().absolute().left(from).top(over).size(to - from, under - over).cursor("grab").onDrag(ui.action("move")),
      instruments.grip([to, under], "stretch").cursor("ResizeUpLeftDownRight"),
    ];
    return [
      instruments.mount(ui.fixed(width, height, gp.div().relative().size(width, height).children(parts)), {}, { position: height / 2 }),
      sides("size"), sides("window"),
      ui.ports(ui.number("density", { min: 0.5, max: 4, step: 0.5, unit: "×" }), { output: "density" }),
    ];
  },
});
