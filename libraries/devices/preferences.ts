import { boolean, gp, instruments, node, output, ui, setting } from "@gemma/core";
import { arrived } from "@gemma/core/internal.ts";

const { jack, low, mint } = instruments, width = 236, height = 2 * jack, page = 78, left = 12, top = 8, tall = height - 2 * top;
const inks = [{ ground: "#f2efe4", line: "#a9a697", mark: "#3c6fd1" }, { ground: "#161d2b", line: "#55607a", mark: "#8fb4ff" }];

const wave = (x: number, y: number, long: number, high: number, still: boolean) => still ? `M${x} ${y}h${long}` : `M${x} ${y}` + Array.from({ length: 4 }, (_, i) => `q${long / 8} ${i % 2 ? high : -high} ${long / 4} 0`).join("");

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9" r="6.8"/><path d="M9 2.2a6.8 6.8 0 0 1 0 13.6Z" fill="currentColor"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Preferences", description: "See whether the visitor of a web page wants dark colors or less motion",
  tags: ["web", "website", "html", "browser", "dark mode", "light mode", "night", "theme", "color scheme", "reduced motion", "accessibility", "visitor", "input"],
  settings: { dark: setting(boolean(), false), lessMotion: setting(boolean(), false) },
  outputs: {
    dark: output(boolean(), "On when the visitor or the page asks for dark colors."),
    lessMotion: output(boolean(), "On when the visitor asked for less motion on the screen."),
  },
  connect({ watch, emit }) {
    watch("Preferences", ([dark, lessMotion]: readonly [boolean, boolean]) => emit({ dark, lessMotion }));
  },
  inFilm: true,
  execute: ({ dark, lessMotion }) => arrived() ?? { dark, lessMotion },
  display({ config, outputs }) {
    const rows = ([["dark", "Dark"], ["lessMotion", "Less motion"]] as const).map(([name, said]) => [name, said, outputs[name] ?? config[name]] as const);
    const [[, , dark], [, , still]] = rows, { ground, line, mark } = inks[Number(dark)], calm = instruments.travel("calm", still ? 0 : 1);
    const face = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      p.draw.rect(left, top, page, tall, { radius: 4, fill: ground });
      p.line(left + 8, top + 10, left + 34, top + 10, line, 2.4);
      p.path(wave(left + 8, top + tall / 2 + 3, page - 16, 26 * calm, still && !calm), mark, 2.4);
      p.line(left + 8, top + tall - 8, left + page - 18, top + tall - 8, line, 2.4);
      rows.forEach(([, said, on], i) => {
        const y = (i + 0.5) * jack;
        p.text(said, left + page + 16, y + 5, on ? mint : low, 13, "start");
        p.lamp(on, width - 16, y, 7);
      });
    });
    const press = rows.map(([name], i) => gp.div().absolute().left(0).top(i * jack).size(width, jack).cursor("pointer").onPress(ui.flip(name)));
    return [instruments.mount(ui.fixed(width, height, gp.div().relative().size(width, height).children([face, ...press])), {}, Object.fromEntries(rows.map(([name], i) => [name, (i + 0.5) * jack])))];
  },
});
