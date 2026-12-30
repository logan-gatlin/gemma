import { gp, type Monitor, write, type Picture, type Address } from "@gemma/core";
import { addressName, nodeError, monitor, windowPress, windows } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

const width = 284, height = 146, { min, max } = Math;

function places(monitors: readonly Monitor[]) {
  const left = min(...monitors.map(m => m.place[0])), top = min(...monitors.map(m => m.place[1]));
  const wide = max(...monitors.map(m => m.place[0] + m.place[2])) - left, high = max(...monitors.map(m => m.place[1] + m.place[3])) - top;
  const { scale, box: [x, y] } = gp.fit([wide, high], { width, height }, 10);
  return monitors.map(({ place: [at, up, w, h], ...m }) => ({
    ...m, x: x + (at - left) * scale + 2, y: y + (up - top) * scale + 2, w: w * scale - 4, h: h * scale - 1,
  }));
}

function dashes(x: number, y: number, w: number, h: number) {
  const side = (long: number, at: (n: number) => string) => {
    const count = Math.round(long / 9), step = long / (count - 0.4);
    return Array.from({ length: count }, (_, i) => `M${at(i * step)}L${at(i * step + 0.6 * step)}`).join("");
  };
  return [y, y + h].map(up => side(w, n => `${x + n} ${up}`)).join("") + [x, x + w].map(along => side(h, n => `${along} ${y + n}`)).join("");
}

type Row = {
  /** The picture to show. */
  image: Picture | null;
};

export default class Screen {
  static meta = {
    name: "Screen",
    description: "Show a picture on a whole monitor or projector",
    tags: ["output", "projector", "fullscreen", "full screen", "monitor", "display", "window", "beamer", "show", "stage", "present", "projection"],
    accent: "#b7c4ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 3H16.2V12.4H1.8Z" fill="currentColor" fill-opacity=".35"/><path d="M9 12.4V15.4M5.6 15.4H12.4"/>
    </svg>`,
  };
  monitor: Address<"screen:", "save"> = "";

  execute(given: readonly Row[]) {
    const target = monitor();
    if (target && !given.length) write(target, null);
    return given.map(({ image }) => {
      if (target) write(target, image);
      return {};
    });
  }

  display({ image }: Row) {
    const saved = this.monitor, error = nodeError();
    const { monitors, open } = windows(), near = monitors.filter(m => !m.gone || m.id === open), shown = near.length ? places(near) : [];
    const desk = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!shown.length || error) return void p.show(null, 0, 0, width, height);
      for (const { id, name, gone, x, y, w, h, width: across, height: tall } of shown) {
        const live = id === open;
        if (gone) p.path(dashes(x, y, w, h), { stroke: "hand", width: 1.5 });
        else p.rect(x, y, w, h, { fill: live ? "#000000" : "key", radius: 5 });
        if (live && !gone) {
          if (image) p.show(image, x + 2, y + 2, w - 4, h - 4);
        } else {
          const color = gone ? "hand" : "bright", low = !gone && h < 62;
          p.show(name, x + 4, y + h / 2 - (gone ? 17 : low ? 20 : 29), w - 8, 16, { size: 12, color });
          if (!low) p.show(gone ? "Disconnected" : `${across} × ${tall}`, x + 4, y + h / 2 - (gone ? 1 : 13), w - 8, 16, { size: 11, color });
        }
        if (!gone && !live) {
          const [a, b] = [x + w / 2, y + h - 17];
          p.path(`M${a - 4} ${b - 4.5}a6 6 0 1 0 8 0M${a} ${b - 7}v6`, { stroke: "bright", width: 1.7 });
        }
        if (!gone && (live || name === addressName(saved))) p.rect(x + 1, y + 1, w - 2, h - 2, { stroke: "hand", width: 2, radius: 4 });
      }
    });
    const keys = shown.map(m => gp.div().absolute().left(m.x).top(m.y).size(m.w, m.h).cursor("pointer").onPress(windowPress("monitor", m.id)));
    return plate(desk.relative().children(keys).ports({ input: "image" }));
  }
}
