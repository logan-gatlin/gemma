import { boolean, endings, input, instruments, number, role, string, texture, ui } from "@gemma/core";
import { develop } from "./develop.js";

const width = 266, height = 172, rim = 10, foot = 22;
const kinds = { filters: [["Films", endings.Films]] };

const now = () => performance.now() / 1000;

export default {
  name: "Video", accent: "#7fb7e8",
  description: "The picture of a film at a time",
  tags: ["film", "movie", "clip", "footage", "file", "mp4", "mov", "mkv", "webm", "gif", "play", "loop", "open", "import"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="M7.4 6.4v5.2L11.8 9z" fill="currentColor"/>
  </svg>`,
  inputs: { path: input(string(), ""), position: role("optional", number()), loop: input(boolean(), true) },
  outputs: { image: texture(), length: number() },
  labels: { inputs: { path: "File", position: "Time" } },
  lasts: "length",
  execute({ inputs: { path, position, loop }, connected, openFilm, report }) {
    if (!path) return null;
    const film = openFilm(path);
    if (!film) return null;
    const { seconds } = film, at = connected.includes("position") ? position : now();
    report({ seconds });
    const picture = at === null || loop === null ? null : film.show(instruments.around(at, seconds, loop));
    return { image: picture && develop(film, picture), length: seconds };
  },
  display(context) {
    const { ports, report, error } = context, path = instruments.sample(context, "path"), loop = instruments.sample(context, "loop") === true;
    const image = context.output("image"), seconds = path && !error ? report?.seconds : undefined;
    const position = ports.position.connected ? ports.position.value : now(), at = seconds === undefined ? null : instruments.around(position, seconds, loop);
    const panel = instruments.picturePanel(image, { width, height, foot, fault: error, paint(p) {
      instruments.reelFoot(p, { width, base: height - 8, seconds, at });
      if (at === null || !(seconds > 0)) return;
      const long = width - 2 * rim, part = Math.max(0, Math.min(1, at / seconds)), y = height - foot - 0.5;
      p.line(rim, y, rim + long, y, "#3a4548", 2);
      if (part) p.line(rim, y, rim + long * part, y, instruments[loop ? "amber" : "mint"], 2);
    } });
    return [
      instruments.mount(panel, { position: height / 2 }, { image: height / 2, length: height - 12 }),
      instruments.fileLine(context, "path", { width, press: ui.file("path", kinds) }),
      instruments.bank("loop", [false, true], { labels: ["Once", "Loop"], width }),
    ];
  },
};
