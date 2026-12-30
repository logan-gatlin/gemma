import { all, read } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

type Place = readonly [at: number, most: number, window: number, section: number, long: number, scene: number, high: number, inset: number, stuck: number];
const width = 236, height = 192, left = 16, top = 12, tall = height - 2 * top, wide = 86;
const screen = 1080, pages = 5, band = [1, 3], step = tall / pages, [start, long] = band.map(n => n * step);

const share = (at: number, from: number, to: number) => to > from ? clamp((at - from) / (to - from)) : 0;
function scrolled([at, most, window, section, long, scene, high, inset, stuck]: Place) {
  const held = long - stuck;
  return {
    section: stuck && held >= 1 ? share(at, section - inset, section - inset + held) : share(at, Math.max(0, section - window), Math.min(most, section + long)),
    window: share(at, scene - window, scene + high),
    page: share(at, 0, most),
    position: at,
  };
}
function drawn(page: number): Place {
  const most = screen * (pages - 1), at = page * most, [start, long] = band.map(n => n * screen);
  return [at, most, screen, start, long, clamp(at, start, start + long - screen), screen, 0, screen];
}

type Result = {
  /** How far the scene has come through its section of the page, from 0 to 1. */
  section: number | null;
  /** How far the scene has moved up through the window, from 0 below it to 1 above it. */
  window: number | null;
  /** How far down the page is, from 0 to 1. */
  page: number | null;
  /** How far down the page is, in pixels. */
  position: number | null;
};

export default class Scroll {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <rect x="5.2" y="1.8" width="7.6" height="14.4" rx="3.8"/><path d="M9 5v2.6M7.4 11.4 9 13l1.6-1.6"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Scroll",
    description: "Follow how far a web page has scrolled",
    tags: ["web", "website", "html", "browser", "page", "scrollbar", "wheel", "parallax", "sticky", "progress", "section", "scrub", "input"],
  };
  page = 0;

  execute(): Result[] {
    const at = read("page:Scroll");
    return [scrolled(at ? [at.at, at.end, at.windowHeight, at.sectionTop, at.sectionHeight, at.top, at.height, at.stick, at.stickHeight] : drawn(this.page))];
  }

  display() {
    const view = all<Scroll>(), outputs = view.outputs[view.index] ?? {};
    const page = outputs.page ?? this.page, frame = top + clamp(page) * (tall - step), scene = clamp(frame, top + start, top + start + long - step);
    const rows = ["section", "window", "page", "position"] as const, line = height / rows.length;
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.rect(left, top, wide, tall, { radius: 3, fill: "#314547" });
      for (const y of [top, top + start + long])
        for (let i = 0; i < 4; i++) p.path(`M${left + 7} ${y + 6 + 7 * i}h${wide - (i === 3 ? 32 : 14)}`, { stroke: "quiet", width: 2, opacity: 0.6 });
      p.rect(left, top + start, wide, long, { fill: "#1b3031", stroke: "faint" });
      p.rect(left + 5, scene + 4, wide - 10, step - 8, { fill: "#25514b", stroke: "cable", radius: 2 });
      p.circle(left + 62, scene + 11, 3, "cable");
      p.path(`M${left + 10} ${scene + step - 8}l19 -14l15 11l8 -6l14 9Z`, { fill: "cable" });
      p.rect(left - 5, frame, wide + 10, step, { radius: 4, stroke: "hand", width: 2 });
      p.rect(left + wide + 1, frame + step / 2 - 12, 10, 24, { fill: "handle", color: "hand", radius: 4 });
      rows.forEach((name, i) => p.show(outputs[name], 122, i * line + 6, width - 134, line - 12, {
        align: "end", size: 19, unit: name === "position" ? "px" : "%",
        ...name === "page" && page === this.page && { type: "page", min: 0, max: 1, step: 0.001 },
      }));
    }).cursor("ns-resize").onDrag(({ y }) => ({ page: Math.round(1000 * clamp((y - top - step / 2) / (tall - step))) / 1000 }), { follows: true });
    rows.forEach((output, i) => face.ports({ output, at: (i + 0.5) / rows.length }));
    return plate(face);
  }
}
