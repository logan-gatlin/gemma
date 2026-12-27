import { node, number, output, vector, setting, read, type Pull } from "@gemma/core";
import { densityOfPage, clamp } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate } from "@gemma/ui";

const width = 236, height = 164, edge = 12, bar = 18, most = 32768, cx = width / 2, cy = (height + bar) / 2;
const sides = (key: string) => field(key, { label: "", names: ["Width", "Height"], min: 1, max: most, step: 1 });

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
  execute({ size, position, window, density }) {
    const page = read("page:Area");
    return page ? { size: [page.width, page.height], position: [page.x, page.y], window: [page.windowWidth, page.windowHeight], density: densityOfPage() }
      : { size, position, window, density };
  },
  display(given, outputs) {
    const size = outputs.size ?? given.size, position = outputs.position ?? given.position, window = outputs.window ?? given.window;
    const scale = Math.min((width - 2 * edge) / window[0], (height - bar - 2 * edge) / window[1]);
    const [w, h] = window.map(n => n * scale), left = cx - w / 2, top = cy - h / 2;
    const [x, y] = [cx + position[0] * scale, cy - position[1] * scale];
    const [[from, to], [over, under]] = [x, y].map((n, i) => [-1, 1].map(side => clamp(n + side * size[i] * scale / 2, 8, [width, height][i] - 8)));
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.rect(left, top - bar, w, h + bar, { radius: 4, fill: "#2c4345", stroke: "quiet" });
      p.rect(left, top - bar, w, bar, { radius: 4, fill: "#45595b" });
      if (w >= 32) for (const i of [0, 1, 2]) p.circle(left + 8 + 8 * i, top - bar / 2, 2.4, "quiet");
      p.rect(from, over, to - from, under - over, { radius: 2, fill: "#78eacd30", stroke: "cable", width: 1.5 });
      p.path(`M${cx} ${cy - 9}v18M${cx - 9} ${cy}h18`, { stroke: "quiet", width: 1.5 });
      p.circle(clamp(x, 8, width - 8), clamp(y, 8, height - 8), 4, "cable");
      p.rect(0, 0, width, height, { cursor: "grab", onDrag: {
        position: ({ dx, dy }) => [moved(position[0], dx, 1 / scale, { stops: [0] }), moved(position[1], -dy, 1 / scale, { stops: [0] })],
      } });
      const stretch = { size: ({ dx, dy }: Pull) => [dx, dy].map((d, i) => Math.round(moved(size[i], d, 2 / scale, { min: 1, max: most }))) };
      p.circle(to, under, 7, { fill: "handle", color: "hand" });
      p.circle(to, under, 13, { cursor: "ResizeUpLeftDownRight", onDrag: stretch });
    });
    return plate(face, field("position", { label: "" }), sides("size"), sides("window"), field("density", { label: "", min: 0.5, max: 4, step: 0.5, unit: "×" }));
  },
});
