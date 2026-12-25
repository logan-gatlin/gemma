import { clamp, instruments, number, output, ui } from "@gemma/core";

const { amber, dim, jack, low, mint } = instruments;
const width = 236, height = 4 * jack, left = 14, top = 13, tall = height - 2 * top, wide = 66, right = left + wide + 24, screen = 1080, pages = 5, band = [1, 3];

const share = (at, from, to) => to > from ? clamp((at - from) / (to - from)) : 0;
function scrolled([at, most, window, section, long, scene, high, inset, stuck]) {
  const held = long - stuck;
  return {
    section: stuck && held >= 1 ? share(at, section - inset, section - inset + held) : share(at, Math.max(0, section - window), Math.min(most, section + long)),
    window: share(at, scene - window, scene + high),
    page: share(at, 0, most),
    position: at,
  };
}
function drawn(page) {
  const most = screen * (pages - 1), at = page * most, [start, long] = band.map(n => n * screen);
  return [at, most, screen, start, long, clamp(at, start, start + long - screen), screen, 0, screen];
}

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="5.2" y="1.8" width="7.6" height="14.4" rx="3.8"/><path d="M9 5v2.6M7.4 11.4 9 13l1.6-1.6"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Scroll", description: "Follow how far a web page has scrolled",
  tags: ["web", "website", "html", "browser", "page", "scrollbar", "wheel", "parallax", "sticky", "progress", "section", "scrub", "input"],
  config: { page: 0 },
  validate: { page: number({ min: 0, max: 1 }) },
  outputs: {
    section: output(number(), "How far the scene has come through its section of the page, from 0 to 1."),
    window: output(number(), "How far the scene has moved up through the window, from 0 below it to 1 above it."),
    page: output(number(), "How far down the page is, from 0 to 1."),
    position: output(number(), "How far down the page is, in pixels."),
  },
  connect: ({ watch, emit }) => { watch("Scroll", page => emit(scrolled(page))); },
  inFilm: true,
  execute: ({ config, arrived }) => arrived ?? scrolled(drawn(config.page)),
  actions: {
    move: ({ y }) => ({ page: Math.round(1000 * clamp((y - top - tall / pages / 2) / (tall - tall / pages))) / 1000 }),
  },
  display({ config, outputs }) {
    const { section, window, page = config.page, position } = outputs, step = tall / pages, [start, long] = band.map(n => n * step), frame = top + page * (tall - step), scene = clamp(frame, top + start, top + start + long - step);
    const rows = [["Section", section, "%"], ["Window", window, "%"], ["Page", page, "%"], ["Position", position, "px"]], line = i => (i + 0.5) * jack;
    const face = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      p.draw.rect(left, top, wide, tall, { radius: 3, fill: "#2c4345" });
      for (let y = top + 7, i = 0; y < top + tall - 4; y += 7.4, i++)
        if (y < top + start || y > top + start + long) p.line(left + 7, y, left + wide - 7 - 11 * (i % 4 === 3), y, dim, 2);
      p.draw.rect(left, top + start, wide, long, { fill: "#1b3031", stroke: dim });
      p.draw.rect(left + 5, scene + 4, wide - 10, step - 8, { radius: 2, fill: mint + "38", stroke: mint });
      p.draw.rect(left - 5, frame, wide + 10, step, { radius: 4, fill: amber + "12", stroke: amber, strokeWidth: 2 });
      rows.forEach(([name, value, unit], i) => {
        p.text(name, right, line(i) + 5, low, 13, "start");
        p.text(value == null ? "—" : unit === "%" ? `${Math.round(100 * value)} %` : `${Math.round(value)} px`, width - 14, line(i) + 5, mint, 14, "end");
      });
    });
    return [instruments.mount(ui.fixed(width, height, face.cursor("ns-resize").onDrag(ui.action("move"), { follows: true })), {}, Object.fromEntries(rows.map(([name], i) => [name.toLowerCase(), line(i)])))];
  },
};
