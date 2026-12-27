import { instruments, node, number, output, ui, setting, read } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";

type Place = readonly [at: number, most: number, window: number, section: number, long: number, scene: number, high: number, inset: number, stuck: number];
const { amber, dim, glass, jack, low, mint } = instruments;
const width = 236, height = 4 * jack, left = 16, top = 13, tall = height - 2 * top, wide = 76, right = left + wide + 5, tag = 52, screen = 1080, pages = 5, band = [1, 3], percent = { format: "percentage", digits: 3 } as const;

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

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="5.2" y="1.8" width="7.6" height="14.4" rx="3.8"/><path d="M9 5v2.6M7.4 11.4 9 13l1.6-1.6"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Scroll", description: "Follow how far a web page has scrolled",
  tags: ["web", "website", "html", "browser", "page", "scrollbar", "wheel", "parallax", "sticky", "progress", "section", "scrub", "input"],
  settings: { page: setting(number(), 0) },
  outputs: {
    section: output(number(), "How far the scene has come through its section of the page, from 0 to 1."),
    window: output(number(), "How far the scene has moved up through the window, from 0 below it to 1 above it."),
    page: output(number(), "How far down the page is, from 0 to 1."),
    position: output(number(), "How far down the page is, in pixels."),
  },
  execute({ page }) {
    const at = read("page:Scroll");
    return scrolled(at ? [at.at, at.end, at.windowHeight, at.sectionTop, at.sectionHeight, at.top, at.height, at.stick, at.stickHeight] : drawn(page));
  },
  actions: {
    move: ({ y }) => ({ page: Math.round(1000 * clamp((y - top - tall / pages / 2) / (tall - tall / pages))) / 1000 }),
  },
  display({ config, outputs }) {
    const { section, window, position } = outputs, page = outputs.page ?? config.page, step = tall / pages, middle = left + wide / 2, [start, long] = band.map(n => n * step), frame = top + page * (tall - step), scene = clamp(frame, top + start, top + start + long - step);
    const rows = [["section", section, percent], ["window", window, percent], ["page", page, percent], ["position", position, { unit: "px", digits: 4 }]] as const, line = (i: number) => (i + 0.5) * jack;
    const face = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      p.draw.rect(left, top, wide, tall, { radius: 3, fill: "#2c4345" });
      for (let y = top + 7, i = 0; y < top + tall - 4; y += 7.4, i++)
        if (y < top + start || y > top + start + long) p.line(left + 7, y, left + wide - (i % 4 === 3 ? 18 : 7), y, dim, 2);
      p.draw.rect(left, top + start, wide, long, { fill: "#1b3031", stroke: dim });
      p.text("Section", middle, (scene - top - start > step / 2 ? top + start : top + start + long - step) + step / 2 + 4, low, 12);
      p.draw.rect(left + 5, scene + 4, wide - 10, step - 8, { radius: 2, fill: "#25514b", stroke: mint });
      p.text("Scene", middle, scene + step / 2 + 4, mint, 12);
      p.draw.rect(left - 5, frame, wide + 10, step, { radius: 4, stroke: amber, strokeWidth: 2 });
      p.draw.rect(right, frame + step / 2 - 9, tag, 18, { radius: 4, fill: amber });
      p.text("Window", right + tag / 2, frame + step / 2 + 4, glass, 12);
      rows.forEach(([, value, look], i) => p.number(value, { x: right + tag, y: line(i), width: width - 12 - right - tag, ...look }));
    });
    return [instruments.mount(ui.fixed(width, height, face.cursor("ns-resize").onDrag(ui.action("move"), { follows: true })), {}, Object.fromEntries(rows.map(([port], i) => [port, line(i)])))];
  },
});
