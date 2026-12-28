import { boolean, input, node, number, output, texture, optional, address } from "@gemma/core";
import { asClock, cabled, clamp, momentOf, openFilm, soon, wrapped } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { warmUp } from "./develop.ts";

const width = 266, height = 184, rim = 10, rail = height - 28;

function playhead(time: number | null, length: number | null, loop: boolean | null) {
  return wrapped(time !== null && loop && length && length > 0 ? time + 1e-9 : time, length, loop);
}

export default node({
  name: "Video", accent: "#7fb7e8",
  description: "The picture of a film at a time",
  tags: ["film", "clip", "movie", "footage", "file", "mp4", "mov", "mkv", "webm", "gif", "play", "loop", "open", "import", "movie file in", "load", "player", "speed", "slow motion"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="M7.4 6.4v5.2L11.8 9z" fill="currentColor"/>
  </svg>`,
  inputs: {
    file: input(address("video/*"), "", "The path of the film."),
    time: input(optional(number()), null, "The moment to play, in seconds, instead of running by itself."),
    loop: input(boolean({ names: ["Once", "Loop"] }), true, "Whether it starts again after the end."),
  },
  outputs: {
    image: output(texture(), "The picture of the film at this moment."),
    ready: output(boolean(), "On when the picture for this file and time has been decoded."),
    duration: output(number(), "How long it lasts, in seconds."),
  },
  execute(given) {
    const { file: path, loop } = given;
    if (path && cabled("ready")) soon();
    const film = path?.trim() ? openFilm(path) : null;
    if (!film) {
      warmUp();
      return { image: null, ready: false, duration: null };
    }
    const { seconds } = film, at = playhead(momentOf(given), seconds, loop);
    const image = at === null ? null : film.show(at);
    return { image, ready: at !== null && film.ready(at), duration: seconds };
  },
  display({ file, time, loop }, { image, duration, ready, error }) {
    const length = file && !error && duration, at = length ? playhead(momentOf({ time }), length, loop) : null;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.show(image, 5, 5, width - 10, length ? rail - 10 : height - 10);
      if (file) p.circle(width - 14, 14, 5, { fill: ready ? "cable" : "faint", stroke: "#172126" });
      if (!length) return;
      p.show(length, width / 2, rail, width / 2 - rim, 26, asClock({ align: "end", color: "quiet", size: 13 }));
      if (at === null || length < 0) return;
      const x = rim + (width - 2 * rim) * clamp(at / length), color = loop ? "hand" : "cable";
      p.path([[rim, rail], [width - rim, rail]], { stroke: "faint", width: 2 });
      p.path([[rim, rail], [x, rail]], { stroke: color, width: 2 });
      p.circle(x, rail, 3, color);
      p.show(clamp(at, 0, length), rim, rail, width / 2 - rim, 26, asClock({ align: "start", size: 13 }));
    });
    return plate(panel.ports({ output: "ready", at: 14 / height }).ports({ input: "time", output: "image", at: rail / 2 / height }).ports({ output: "duration", at: 1 - 15 / height }),
      field("file"), field("loop"));
  },
});
