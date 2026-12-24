import { boolean, createSound, input, instruments, number, role, sound, string, ui } from "@gemma/core";

const width = 264, height = 124, rim = 10, foot = 14, middle = 57, reach = 38, columns = 122;
const kinds = {
  title: "Choose a sound",
  filters: [["Sounds", ["wav", "flac", "mp3", "m4a", "aac", "ogg", "oga", "opus", "aiff", "aif", "caf", "mka", "webm", "mkv", "mp4", "mov"]]],
};

const now = () => performance.now() / 1000;

function around(position, length, loop) {
  if (!loop || position === null || !(length > 0)) return position;
  const rest = position % length;
  return rest < 0 ? rest + length : rest;
}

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

function time(seconds) {
  const tenths = Math.round(seconds * 10), pair = n => String(n).padStart(2, "0");
  const [hours, minutes, rest] = [Math.floor(tenths / 36000), Math.floor(tenths / 600) % 60, `${pair(Math.floor(tenths / 10) % 60)}.${tenths % 10}`];
  return hours ? `${hours}:${pair(minutes)}:${rest}` : `${minutes}:${rest}`;
}

function tape(name, note, fault, file, position, loop) {
  const { mint, amber, low } = instruments, base = height - 8;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (name) p.text(rim, base, name, file ? mint : low, 11, "start", width - (file ? 126 : 20));
    if (!file) return void (fault ? instruments.complain(p, fault, width, height - foot) : p.text(width / 2, middle + 5, note, low, 13));
    const length = time(file.seconds), end = width - rim - 11 * instruments.measure("/" + length) - 6, at = around(position, file.seconds, loop);
    p.text(width - rim, base, length, low, 11, "end");
    if (at !== null) {
      p.text(end, base, time(Math.max(0, Math.min(file.seconds, at))), "#f3f8ef", 11, "end");
      p.text(end + 3, base, "/", low, 11, "start");
    }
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
  inputs: { path: input(string(), ""), position: role("optional", number()), loop: input(boolean(), false) },
  outputs: { sound: sound(), length: number() },
  labels: { inputs: { path: "File", position: "Time" } },
  execute({ inputs: { path, position, loop }, connected, openSound, report }) {
    if (!path) return null;
    const file = openSound(path);
    if (!file) return null;
    report(file);
    const at = connected.includes("position") ? position : now();
    return {
      sound: createSound("clip", { file: path, position: loop === null ? null : around(at, file.seconds, loop) }),
      length: file.seconds,
    };
  },
  display(context) {
    const { ports, report, error } = context, path = instruments.sample(context, "path"), loop = instruments.sample(context, "loop") === true;
    const name = path?.split(/[\\/]/).pop(), position = ports.position.connected ? ports.position.value : now();
    const panel = tape(name, path ? "Reading" : "No sound", error, path ? report : null, position, loop);
    return [
      instruments.mount(ui.fixed(width, height, panel), { position: middle, path: height - 12 }, { sound: middle, length: height - 12 }),
      instruments.springKeys([[ui.file("path", kinds), "Choose…", ports.path.connected]], { width }),
      instruments.bank("loop", [false, true], { width }),
      ui.details([ui.textEditor("path", { label: "From the project folder" })], { id: "path", label: "File" }),
    ];
  },
};
