import { all, type Address, type Names, type Picture } from "@gemma/core";
import { asClock, cabled, clamp, momentOf, nodeError, openFilm, soon, wrapped } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { warmUp } from "./develop.ts";

const width = 266, height = 184, rim = 10, rail = height - 28;

function playhead(time: number | null, length: number | null, loop: boolean | null) {
  return wrapped(time !== null && loop && length && length > 0 ? time + 1e-9 : time, length, loop);
}

type Row = {
  /** The path of the film. */
  file: Address<"video/*"> | null;
  /** The moment to play, in seconds, instead of running by itself. */
  time?: number | null;
  /** Whether it starts again after the end. */
  loop: boolean & Names<["Once","Loop"]> | null;
};

type Result = {
  /** The picture of the film at this moment. */
  image: Picture | null;
  /** On when the picture for this file and time has been decoded. */
  ready: boolean | null;
  /** How long it lasts, in seconds. */
  duration: number | null;
};

export default class Video {
  static meta = {
    name: "Video",
    accent: "#7fb7e8",
    description: "The picture of a film at a time",
    tags: ["film", "clip", "movie", "footage", "file", "mp4", "mov", "mkv", "webm", "gif", "play", "loop", "open", "import", "movie file in", "load", "player", "speed", "slow motion"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="M7.4 6.4v5.2L11.8 9z" fill="currentColor"/>
    </svg>`,
  };
  file: Address<"video/*"> = "";
  loop: boolean & Names<["Once","Loop"]> = true;

  execute(given: readonly Row[]): Result[] {
    return given.map((row, index) => {
      const { file: path, loop } = row;
      if (path && cabled("ready")) soon();
      const film = path?.trim() ? openFilm(path, index) : null;
      if (!film) {
        warmUp();
        return { image: null, ready: false, duration: null };
      }
      const { seconds } = film, at = playhead(momentOf(row), seconds, loop);
      const image = at === null ? null : film.show(at);
      return { image, ready: at !== null && film.ready(at), duration: seconds };
    });
  }

  display({ file, time, loop }: Row) {
    const { outputs, index } = all<Video>(), { image, duration, ready } = outputs[index] ?? {};
    const length = file && !nodeError() && duration, at = length ? playhead(momentOf({ time }), length, loop) : null;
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
  }
}
