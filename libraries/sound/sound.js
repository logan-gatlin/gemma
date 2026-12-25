import { boolean, createSound, endings, input, instruments, number, role, sound, string, ui } from "@gemma/core";

const width = 264, height = 124, rim = 10, foot = 14, middle = 57, reach = 38, columns = 122;
const kinds = {
  filters: [["Sounds", endings.Sounds]],
};

const now = () => performance.now() / 1000;

const outlines = new WeakMap();
function outline(shape) {
  if (!outlines.has(shape)) {
    const step = (width - 2 * rim) / columns, place = (k, side) => `${(rim + k * step).toFixed(1)} ${(middle + side).toFixed(1)}`;
    const peaks = Array.from({ length: columns + 1 }, (_, k) => {
      const from = Math.floor(k * shape.length / (columns + 1)), to = Math.max(from + 1, Math.floor((k + 1) * shape.length / (columns + 1)));
      return Math.max(0.6, reach * Math.min(1, Math.max(...shape.slice(from, to))));
    });
    outlines.set(shape, "M" + peaks.map((peak, k) => place(k, -peak)).join("L") + "L" + peaks.map((peak, k) => place(k, peak)).reverse().join("L") + "Z");
  }
  return outlines.get(shape);
}

function tape(fault, file, position, loop) {
  const { amber, low } = instruments, at = file && instruments.around(position, file.seconds, loop);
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
    const part = at / file.seconds, x = rim + (width - 2 * rim) * Math.max(0, Math.min(1, part));
    if (part < 1) p.draw.rect(x, 4, width - 4 - x, height - foot - 8, { fill: "#14252899" });
    p.line(x, 26, x, height - foot - 12, part < 0 || part >= 1 ? low : "#f3f8ef", 1.6);
  });
}

export default {
  name: "Sound", accent: "#f0a35e",
  description: "The sound of a file, such as a WAV, FLAC or MP3",
  tags: ["audio", "music", "song", "sample", "clip", "file", "wav", "flac", "mp3", "aac", "ogg", "opus", "loop", "open", "import"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 7.6v2.8M4.8 5v8M7.6 2.6v12.8M10.4 6v6M13.2 3.8v10.4M16 7.6v2.8"/>
  </svg>`,
  inputs: {
    file: input(string(), "", "The path of the sound file."),
    time: [role("optional", number()), "The moment to play, in seconds, instead of running by itself."],
    loop: input(boolean(), true, "Whether it starts again after the end."),
  },
  outputs: {
    sound: [sound(), "The sound of the file."],
    duration: [number(), "How long it lasts, in seconds."],
  },
  lasts: "duration",
  execute({ inputs: { file: path, time, loop }, connected, openSound, report }) {
    if (!path?.trim()) return null;
    const file = openSound(path);
    if (!file) return null;
    report(file);
    const driven = connected.includes("time"), at = driven ? time : now();
    return {
      sound: createSound("clip", {
        file: path, position: loop === null ? null : instruments.around(at, file.seconds, loop), ...!driven && loop !== null && { loop },
      }),
      duration: file.seconds,
    };
  },
  display(context) {
    const { ports, report, error } = context, path = instruments.sample(context, "file"), loop = instruments.sample(context, "loop") === true;
    const position = ports.time.connected ? ports.time.value : now();
    const panel = tape(error, path ? report : null, position, loop);
    return [
      instruments.mount(ui.fixed(width, height, panel), { time: middle }, { sound: middle, duration: height - 12 }),
      ui.textLine("file", { press: ui.file("file", kinds) }),
      ui.select("loop", { labels: ["Once", "Loop"] }),
    ];
  },
};
