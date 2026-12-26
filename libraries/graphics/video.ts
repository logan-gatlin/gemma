import { boolean, clamp, endings, input, instruments, momentOf, node, number, output, string, texture, ui, wrapped } from "@gemma/core";

const width = 266, height = 172, rim = 10, foot = 22;
const kinds = { filters: [["Films", endings.Films]] } as const;

export default node({
  name: "Video", accent: "#7fb7e8",
  description: "The picture of a film at a time",
  tags: ["film", "clip", "movie", "footage", "file", "mp4", "mov", "mkv", "webm", "gif", "play", "loop", "open", "import", "movie file in", "load", "player", "speed", "slow motion"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="M7.4 6.4v5.2L11.8 9z" fill="currentColor"/>
  </svg>`,
  inputs: {
    file: input(string(), "", "The path of the film."),
    time: input(number(), null, "The moment to play, in seconds, instead of running by itself.", { role: "optional" }),
    loop: input(boolean(), true, "Whether it starts again after the end."),
  },
  outputs: {
    image: output(texture(), "The picture of the film at this moment."),
    duration: output(number(), "How long it lasts, in seconds."),
  },
  types: {} as { report: { readonly seconds: number } },
  lasts: "duration",
  execute(context) {
    const { inputs: { file: path, loop }, openFilm, report } = context;
    if (!path?.trim()) return null;
    const film = openFilm(path);
    if (!film) return null;
    const { seconds } = film, at = wrapped(momentOf(context), seconds, loop);
    report({ seconds });
    return { image: at === null ? null : film.show(at), duration: seconds };
  },
  display(context) {
    const { report, error } = context, path = instruments.sample(context, "file"), loop = instruments.sample(context, "loop") === true;
    const image = context.outputs.image, seconds = path && !error ? report?.seconds : undefined;
    const at = seconds === undefined ? null : wrapped(momentOf(context), seconds, loop);
    const panel = instruments.picturePanel(image, { width, height, foot, fault: error, paint(p) {
      instruments.reelFoot(p, { width, base: height - 8, seconds, at });
      if (at === null || !seconds || seconds < 0) return;
      const long = width - 2 * rim, part = clamp(at / seconds), y = height - foot - 0.5;
      p.line(rim, y, rim + long, y, "#3a4548", 2);
      if (part) p.line(rim, y, rim + long * part, y, instruments[loop ? "amber" : "mint"], 2);
    } });
    return [
      instruments.mount(panel, { time: height / 2 }, { image: height / 2, duration: height - 12 }),
      ui.textLine("file", { press: ui.file("file", kinds) }),
      ui.select("loop", { labels: ["Once", "Loop"] }),
    ];
  },
});
