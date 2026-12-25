import { any, boolean, gp, input, instruments, role, sound, string, texture, ui } from "@gemma/core";
import { mediaIn, written } from "./formats.js";

const uses = { png: ["image"], exr: ["image"], mp4: ["image", "sound"], wav: ["sound"], csv: ["data"], json: ["data"] }, things = ["image", "sound", "data"];
const width = 246, pitch = instruments.jack, height = 4 * pitch, glass = width - 74, at = width - 34;
const endings = Object.keys(uses), rows = [...things, "save"];

const endingOf = file => /\.(\w+)$/.exec(file?.trim() ?? "")?.[1].toLowerCase();
const lasts = ending => ending === "mp4" || ending === "wav";
const named = thing => thing[0].toUpperCase() + thing.slice(1);
const isUsed = thing => file => uses[endingOf(file)]?.includes(thing) ?? true;

function hindrance({ inputs, connected, saver }) {
  const file = inputs.file?.trim(), ending = endingOf(file), needed = uses[ending]?.[0];
  if (!file) return "Give the file a name first.";
  if (!needed) return "The name has to end in .png, .exr, .mp4, .wav, .csv or .json.";
  if (inputs[needed] === null) return connected.includes(needed) ? `There is no ${needed} yet.` : `Connect a cable to ${named(needed)}.`;
  const held = needed === "data" && mediaIn(inputs.data);
  if (held) return `The data holds ${held}, and a .${ending} file has no room for that.`;
  if (lasts(ending) && !saver.playing) return "Press play first. Films and sounds are recorded while the project plays.";
  return null;
}

function begin({ inputs, saver }) {
  const { image, sound, data } = inputs, file = inputs.file.trim(), ending = endingOf(file);
  const text = uses[ending].includes("data") ? written(ending, data) : null;
  saver.start(file);
  if (text !== null) saver.text(text);
  if (uses[ending].includes("image")) saver.picture(image);
  if (uses[ending].includes("sound")) saver.sound(sound);
  if (!lasts(ending)) saver.finish();
}

const length = seconds => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

export default {
  name: "Save",
  saves: true,
  config: { savePressed: false },
  inputs: {
    image: [role("optional", texture()), "The picture to save, or to film."],
    sound: [role("optional", sound()), "The sound to save, or to put in the film."],
    data: [role("optional", any()), "The rows or values to save."],
    save: [role("optional", boolean()), "Saves when this turns on; a film or a sound records until it turns off."],
    file: input(string(), "", "The path of the file to write; its ending decides what is saved."),
  },
  when: Object.fromEntries(things.map(thing => [thing, { file: isUsed(thing) }])),
  outputs: { savedFile: [string(), "The path of the file, once it is written."] },
  execute(context) {
    const { inputs, config: { savePressed }, saver, report } = context;
    const key = saver.turned("key", savePressed), cable = saver.turned("save", inputs.save === true);
    if (saver.seconds !== null) {
      if (key || cable === false) saver.finish();
      else {
        saver.picture(inputs.image);
        saver.sound(inputs.sound);
      }
    } else if (key || cable && saver.playing || saver.refused) {
      const trouble = hindrance(context);
      saver.complain(trouble);
      if (!trouble && (key || cable)) begin(context);
    }
    const { seconds, busy, name, saved } = saver;
    report({ seconds: seconds === null ? null : Math.floor(seconds), busy, name, saved: saved !== null });
    return { savedFile: saved };
  },
  display({ config: { savePressed }, ports, report, error }) {
    const { seconds = null, busy = false, name = null, saved = false } = report ?? {}, on = seconds !== null;
    const { mint, red, amber } = instruments, middle = height / 2;
    const panel = instruments.face(width, height, p => {
      p.well(0, 0, glass, height);
      if (error) instruments.complain(p, error, glass, height);
      else if (on) {
        p.lamp(22, middle - 8, true, 5, red);
        p.text(36, middle - 1, length(seconds), instruments.ivory, 22, "start", glass - 46);
        p.text(16, middle + 22, name, mint, 13, "start", glass - 28);
      } else if (busy || saved) {
        p.lamp(22, middle - 11, true, 5, busy ? amber : mint);
        p.text(36, middle - 6.5, busy ? "Saving" : "Saved", busy ? amber : mint, 13, "start");
        p.text(16, middle + 17, name, instruments.ivory, 15, "start", glass - 28);
      } else endings.forEach((ending, i) => {
        const color = ending === endingOf(ports.file.value) ? mint : instruments.low, y = middle + (i - (endings.length - 1) / 2) * 24 + 4;
        p.text(16, y, "." + ending, color, 13, "start");
        p.text(60, y, uses[ending].map(named).join(" + "), color, 13, "start");
      });
      instruments.recordKey(p, at, middle, on, savePressed || ports.save.value === true && !on && busy);
    });
    const press = instruments.recordSpot(at, middle).onPress(ui.hold("savePressed"));
    const face = ui.fixed(width, height, gp.div().relative().size(width, height).children([panel, press]));
    return [
      instruments.mount(face, Object.fromEntries(rows.map((row, i) => [row, (i + 0.5) * pitch]).reverse()), { savedFile: middle }),
      ui.textLine("file", { hint: "Name, such as take.mp4", press: ui.target("file", endings) }),
    ];
  },

  description: "Write a picture, film, sound or table to a file",
  tags: ["export", "record", "write", "render", "file", "png", "exr", "hdr", "openexr", "mp4", "wav", "csv", "json", "movie file out", "capture", "disk", "output", "take", "snapshot", "video", "audio", "spreadsheet"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 2.4v8m-3.2-3L9 10.6l3.2-3.2"/><path d="M2.6 10.6v4.8h12.8v-4.8"/>
  </svg>`,
  accent: "#9bd3a6",
};
