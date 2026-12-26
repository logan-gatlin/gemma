import { boolean, clamp, createSound, endings, input, instruments, memo, momentOf, node, number, output, sound, string, ui, wrapped, type SoundFile } from "@gemma/core";

const width = 264, height = 124, rim = 10, foot = 14, middle = 57, reach = 38, columns = 122;
const kinds = {
  filters: [["Sounds", endings.Sounds]],
} as const;

const outline = memo((shape: readonly number[]) => {
  const step = (width - 2 * rim) / columns, place = (k: number, side: number) => `${(rim + k * step).toFixed(1)} ${(middle + side).toFixed(1)}`;
  const peaks = Array.from({ length: columns + 1 }, (_, k) => {
    const from = Math.floor(k * shape.length / (columns + 1)), to = Math.max(from + 1, Math.floor((k + 1) * shape.length / (columns + 1)));
    return Math.max(0.6, reach * Math.min(1, Math.max(...shape.slice(from, to))));
  });
  return "M" + peaks.map((peak, k) => place(k, -peak)).join("L") + "L" + peaks.map((peak, k) => place(k, peak)).reverse().join("L") + "Z";
});

function tape(fault: string | null, file: SoundFile | null, position: number | null, loop: boolean) {
  const { amber, low } = instruments, at = file && wrapped(position, file.seconds, loop);
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    instruments.reelFoot(p, { width, base: height - 8, seconds: file?.seconds, at });
    if (!file) return void (fault ? instruments.complain(p, fault, width, height - foot) : p.note("—", { y: middle }));
    if (file.shape.length) p.draw.path(outline(file.shape), { fill: "#4f9c89" });
    else p.line(rim, middle, width - rim, middle, "#4f9c89", 1.2);
    if (loop) {
      p.path(`M${width - rim} 22V16q0-4-4-4H${rim + 4}q-4 0-4 4V21`, amber, 1.6);
      p.path(`M${rim - 3.4} 18.6L${rim} 23L${rim + 3.4} 18.6`, amber, 1.6);
    }
    if (at === null || !(file.seconds > 0)) return;
    const part = at / file.seconds, x = rim + (width - 2 * rim) * clamp(part);
    if (part < 1) p.draw.rect(x, 4, width - 4 - x, height - foot - 8, { fill: "#14252899" });
    p.line(x, 26, x, height - foot - 12, part < 0 || part >= 1 ? low : "#f3f8ef", 1.6);
  });
}

export default node({
  name: "Sound", accent: "#f0a35e",
  description: "The sound of a file, such as an MP3, a WAV or a film",
  tags: ["audio", "song", "sample", "clip", "file", "wav", "music", "flac", "mp3", "aac", "ogg", "opus", "loop", "open", "import", "load", "player", "film", "movie", "video", "mp4"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 7.6v2.8M4.8 5v8M7.6 2.6v12.8M10.4 6v6M13.2 3.8v10.4M16 7.6v2.8"/>
  </svg>`,
  inputs: {
    file: input(string(), "", "The path of the sound file."),
    time: input(number(), null, "The moment to play, in seconds, instead of running by itself.", { role: "optional" }),
    loop: input(boolean(), true, "Whether it starts again after the end."),
  },
  outputs: {
    sound: output(sound(), "The sound of the file."),
    duration: output(number(), "How long it lasts, in seconds."),
  },
  types: {} as { report: SoundFile },
  lasts: "duration",
  execute(context) {
    const { inputs: { file: path, loop }, connected, openSound, report } = context;
    if (!path?.trim()) return null;
    const file = openSound(path);
    if (!file) return null;
    report(file);
    const own = !connected.includes("time") && loop !== null;
    return {
      sound: createSound("clip", { file: path, position: wrapped(momentOf(context), file.seconds, loop), ...own && { loop } }),
      duration: file.seconds,
    };
  },
  display(context) {
    const { report, error } = context, path = instruments.sample(context, "file"), loop = instruments.sample(context, "loop") === true;
    const file = path ? report : null, panel = tape(error, file, file && momentOf(context), loop);
    return [
      instruments.mount(ui.fixed(width, height, panel), { time: middle }, { sound: middle, duration: height - 12 }),
      ui.textLine("file", { press: ui.file("file", kinds) }),
      ui.select("loop", { labels: ["Once", "Loop"] }),
    ];
  },
});
