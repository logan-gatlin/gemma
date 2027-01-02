import { internal } from "@gemma/core/internal.ts";
import { read } from "@gemma/core";
import { canvas, field, plate, travel } from "@gemma/ui";
import { bar, browser } from "./spoken.ts";

const width = 266, height = 112, page = width - 49;
const inks = [{ ground: "#f2efe4", line: "#a9a697", mark: "#3c6fd1" }, { ground: "#161d2b", line: "#55607a", mark: "#8fb4ff" }];

type Result = {
  /** On when the visitor or the page asks for dark colors. */
  dark: boolean;
  /** On when the visitor asked for less motion on the screen. @label Reduced motion */
  calm: boolean;
};

export default class VisitorPreferences {
  static [internal] = { access: "network" };
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="9" cy="9" r="6.8"/><path d="M9 2.2a6.8 6.8 0 0 1 0 13.6Z" fill="currentColor"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Visitor Preferences",
    description: "See whether the visitor of a web page wants dark colors or less motion",
    tags: ["web", "website", "html", "browser", "dark mode", "light mode", "night", "theme", "color scheme", "reduced motion", "accessibility", "visitor", "input"],
  };
  colors: "Light" | "Dark" = "Light";
  motion: "Full" | "Reduced" = "Full";

  execute(): Result {
    const page = read("page:Preferences");
    return page ? { dark: page.dark, calm: page.calm } : { dark: this.colors === "Dark", calm: this.motion === "Reduced" };
  }

  display(_: unknown, result?: Result) {
    const { dark = false, calm: still = false } = result ?? {};
    const { ground, line, mark } = inks[Number(dark)], heightOfWave = 26 * travel("wave", still ? 0 : 1);
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      browser(p, 8, 8, page - 16, height - 16);
      p.rect(9, 8 + bar, page - 18, height - 17 - bar, { fill: ground, radius: 3 });
      p.path(`M17 ${17 + bar}h28M17 ${height - 17}H${page - 27}`, { stroke: line, width: 2.4 });
      p.path(`M17 ${(height + bar) / 2}` + Array.from({ length: 4 }, (_, i) => `q${(page - 34) / 8} ${i % 2 ? heightOfWave : -heightOfWave} ${(page - 34) / 4} 0`).join(""), { stroke: mark, width: 2.4 });
      [dark, still].forEach((on, i) => p.show(on, page + 1, 8 + i * height / 2, 42, 40));
    }).ports({ output: "dark", at: 0.25 }).ports({ output: "calm", at: 0.75 }),
    field("colors", { label: "Preview colors" }), field("motion", { label: "Preview motion" }));
  }
}
