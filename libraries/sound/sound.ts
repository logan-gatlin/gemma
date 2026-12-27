import { boolean, createSound, input, node, number, output, sound, typeOf, optional, address } from "@gemma/core";
import { clamp, memo, momentOf, openSound, wrapped, type SoundFile } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";

const width = 264, height = 124, rim = 10, foot = 14, middle = 57, reach = 38, columns = 122;

const outline = memo((shape: readonly number[]) => {
  const step = (width - 2 * rim) / columns, place = (k: number, side: number) => `${(rim + k * step).toFixed(1)} ${(middle + side).toFixed(1)}`;
  const peaks = Array.from({ length: columns + 1 }, (_, k) => {
    const from = Math.floor(k * shape.length / (columns + 1)), to = Math.max(from + 1, Math.floor((k + 1) * shape.length / (columns + 1)));
    return Math.max(0.6, reach * Math.min(1, Math.max(...shape.slice(from, to))));
  });
  return "M" + peaks.map((peak, k) => place(k, -peak)).join("L") + "L" + peaks.map((peak, k) => place(k, peak)).reverse().join("L") + "Z";
});

function tape(file: SoundFile | null, position: number | null, loop: boolean | null) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!file) return void p.show(null, 0, 0, width, height);
    const at = wrapped(position, file.seconds, loop);
    if (file.shape.length) p.path(outline(file.shape), "#4f9c89");
    else p.path([[rim, middle], [width - rim, middle]], { stroke: "#4f9c89", width: 1.2 });
    if (loop) p.path(`M${width - rim} 22V16q0-4-4-4H${rim + 4}q-4 0-4 4V23m-3.4-4.4L${rim} 23l3.4-4.4`, { stroke: "hand", width: 1.6 });
    p.show(file.seconds, width / 2, height - 26, width / 2 - rim, 22, { unit: "s", size: 13, align: "end", color: "quiet" });
    if (at === null || !(file.seconds > 0)) return;
    const part = at / file.seconds, x = rim + (width - 2 * rim) * clamp(part);
    if (part < 1) p.rect(x, 4, width - 4 - x, height - foot - 12, "#14252899");
    p.path([[x, 22], [x, height - foot - 12]], { stroke: part < 0 || part >= 1 ? "quiet" : "bright", width: 1.6 });
    p.show(clamp(at, 0, file.seconds), rim, height - 26, width / 2 - rim, 22, { unit: "s", size: 13, align: "start" });
  }).ports({ input: "time", output: "sound", at: middle / height }).ports({ output: "duration", at: 1 - 15 / height });
}

export default node({
  name: "Sound", accent: "#f0a35e",
  description: "The sound of a file, such as an MP3, a WAV or a film",
  tags: ["audio", "song", "sample", "clip", "file", "wav", "music", "flac", "mp3", "aac", "ogg", "opus", "loop", "open", "import", "load", "player", "film", "movie", "video", "mp4"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 7.6v2.8M4.8 5v8M7.6 2.6v12.8M10.4 6v6M13.2 3.8v10.4M16 7.6v2.8"/>
  </svg>`,
  inputs: {
    file: input(address("audio/*"), "", "The path of the sound file."),
    time: input(optional(number()), null, "The moment to play, in seconds, instead of running by itself."),
    loop: input(boolean({ names: ["Once", "Loop"] }), true, "Whether it starts again after the end."),
  },
  outputs: {
    sound: output(sound(), "The sound of the file."),
    duration: output(number(), "How long it lasts, in seconds."),
  },
  execute(given) {
    const { file: path, loop } = given, track = path?.trim() ? openSound(path) : null;
    if (!path || !track) return { sound: null, duration: null, track: null };
    return {
      sound: createSound("clip", { file: path, position: wrapped(momentOf(given), track.seconds, loop), ...!typeOf("time") && loop !== null && { loop } }),
      duration: track.seconds, track,
    };
  },
  display({ file, time, loop }, { track = null, error }) {
    return plate(tape(file && !error ? track : null, file && track ? momentOf({ time }) : null, loop), field("file"), field("loop"));
  },
});
