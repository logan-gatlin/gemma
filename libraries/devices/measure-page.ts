import { all, read, type Vector2 } from "@gemma/core";
import { densityOfPage, clamp } from "@gemma/core/internal.ts";
import { canvas, field, plate, readout } from "@gemma/ui";
import { bar, browser } from "./spoken.ts";

const width = 266, height = 164, edge = 12, cx = width / 2, cy = (height + bar) / 2;
interface Area { readonly size: Vector2; readonly position: Vector2; readonly window: Vector2; readonly density: number }
const screens = {
  Phone: { size: [1170, 1560], position: [0, 180], window: [1170, 2532], density: 3 },
  Tablet: { size: [1640, 1100], position: [0, 340], window: [1640, 2360], density: 2 },
  Desktop: { size: [1440, 900], position: [0, 0], window: [1920, 1080], density: 1 },
} satisfies Record<string, Area>;
const sides = (key: string, label: string) => field(key, { label, names: ["Width", "Height"], min: 1, max: 32768, step: 1 });
const extent = (size: Vector2) => size.map(n => Number(n.toFixed(1))).join(" × ");

type Result = {
  /** The width and height of the scene, in pixels. */
  size: Vector2 | null;
  /** Where the middle of the scene is, in pixels from the middle of the window. */
  position: Vector2 | null;
  /** The width and height of the window, in pixels. */
  window: Vector2 | null;
  /** How many pixels of the screen make up one pixel of the page. */
  density: number | null;
};

export default class MeasurePage {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <rect x="1.8" y="2.8" width="14.4" height="12.4" rx="1.6"/><path d="M1.8 6h14.4"/><rect x="5" y="8.4" width="6.4" height="4.2" fill="currentColor"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Measure Page",
    description: "Find how large the scene is on a web page, and where in the window it lies",
    tags: ["web", "website", "html", "browser", "window size", "canvas size", "screen size", "viewport", "resolution", "responsive", "resize", "width", "height", "input"],
  };
  preview: "Phone" | "Tablet" | "Desktop" | "Own" = "Desktop";

  ownSize: Vector2 = Object.freeze([1440, 900]);
  ownPosition: Vector2 = Object.freeze([0, 0]);
  ownWindow: Vector2 = Object.freeze([1920, 1080]);
  ownDensity = 1;

  execute(): Result[] {
    const page = read("page:Area"), { preview } = this;
    if (page) return [{ size: [page.width, page.height], position: [page.x, page.y], window: [page.windowWidth, page.windowHeight], density: densityOfPage() }];
    if (preview !== "Own") return [screens[preview]];
    return [{ size: this.ownSize, position: this.ownPosition, window: this.ownWindow, density: this.ownDensity }];
  }

  display() {
    const { preview } = this;
    const view = all<MeasurePage>(), { size, position, window, density } = view.outputs[view.index] ?? {};
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!size || !position || !window) return;
      const scale = Math.min((width - 2 * edge) / window[0], (height - bar - 2 * edge) / window[1]);
      const [w, h] = window.map(n => n * scale), [x, y] = [cx + position[0] * scale, cy - position[1] * scale];
      const [[from, to], [over, under]] = [x, y].map((n, i) => [-1, 1].map(side => clamp(n + side * size[i] * scale / 2, 8, [width, height][i] - 8)));
      browser(p, cx - w / 2, cy - h / 2 - bar, w, h + bar);
      p.rect(from, over, to - from, under - over, { radius: 2, fill: "#78eacd30", stroke: "cable", width: 1.5 });
      const [left, right, upper, lower] = [from + 5, to - 5, over + 5, under - 5], row = lower - 7, line = left + 7;
      if (right - left > 24 && lower - upper > 24) p.path(`M${left} ${row}H${right}m-4 -4l4 4l-4 4M${left + 4} ${row - 4}l-4 4l4 4M${line} ${upper}V${lower}m-4 -4l4 4l4 -4M${line - 4} ${upper + 4}l4 -4l4 4`, { stroke: "cable", width: 1.5 });
    });
    const told = (value: unknown, output: string) => readout(value ?? null, { color: "cable", align: "center" }).ports({ output });
    return plate(face, told(size && extent(size), "size"), told(position, "position"), told(window && extent(window), "window"), told(density && `${density} ×`, "density"),
      field("preview", { label: "In the editor" }),
      ...preview === "Own" ? [sides("ownSize", "Size"), field("ownPosition", { label: "Position" }), sides("ownWindow", "Window"), field("ownDensity", { label: "Density", min: 0.5, max: 4, step: 0.5, unit: "×" })] : []);
  }
}
