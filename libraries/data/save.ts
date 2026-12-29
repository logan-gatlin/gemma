import { any, boolean, choice, number, input, output, sound, string, texture, type Picture, type Sound, type Table, optional, union, array, setting, typeOf, address } from "@gemma/core";
import { asClock, filePicker, mediaIn, recordKey, saver as openSaver, node, type Saver } from "@gemma/core/internal.ts";
import { canvas, field, plate, row } from "@gemma/ui";
import { written } from "./formats.ts";

type Thing = "image" | "sound" | "data";
const uses: Table<readonly Thing[]> = { png: ["image"], jpg: ["image"], exr: ["image"], mp4: ["image", "sound"], wav: ["sound"], csv: ["data"], json: ["data"] }, things: readonly Thing[] = ["image", "sound", "data"];
const endings = Object.keys(uses), rows = [...things, "save"];

const endingOf = (file: string | null) => /\.(\w+)$/.exec(file?.trim() ?? "")?.[1].toLowerCase() ?? "";
const lasts = (ending: string) => ending === "mp4" || ending === "wav";
const density = (ppi: number | null) => ppi === null ? null : Math.round(ppi);
const named = (thing: Thing) => thing[0].toUpperCase() + thing.slice(1);

const stemOf = (file: string | null) => file?.trim().replace(/\.\w+$/, "") || "take";

const usual = (has: (thing: Thing) => boolean) => has("image") ? has("sound") ? "mp4" : "png" : has("sound") ? "wav" : "json";

interface Given {
  readonly savePressed: boolean; readonly depth: string; readonly ppi: number | null;
  readonly image?: Picture | null; readonly sound?: Sound | null; readonly data?: unknown; readonly save?: boolean | null; readonly file: string | null;
}

const has = (name: string) => typeOf(name) !== undefined;
function fileOf({ file }: Given, selected: boolean) {
  if (file?.trim() || has("file")) return file ?? "";
  return `take.${selected && has("image") ? "mp4" : usual(has)}`;
}

function hindrance(given: Given, saver: Saver, file: string) {
  const ending = endingOf(file), needed = uses[ending]?.[0];
  if (saver.selected && !lasts(ending)) return "The name has to end in .mp4 or .wav.";
  if (!given.file?.trim() && !things.some(has)) return "Connect a cable to Image, Sound or Data.";
  if (!file) return "Give the file a name first.";
  if (!needed) return "The name has to end in .png, .jpg, .exr, .mp4, .wav, .csv or .json.";
  if (given[needed] == null) {
    if (!has(needed)) return `Connect a cable to ${named(needed)}.`;
    if (needed !== "sound" && !saver.selected) return `There is no ${needed} yet.`;
  }
  const held = needed === "data" && mediaIn(given.data);
  if (held) return `The data holds ${held === "texture" ? "a picture" : held === "sound" ? "a sound" : "a shape"}, and a .${ending} file has no room for that.`;
  if (lasts(ending) && !saver.playing) return "Press play first. Films and sounds are recorded while the project plays.";
  return null;
}

function record(given: Given, saver: Saver) {
  const file = saver.selected && saver.file !== null ? saver.file : fileOf(given, saver.selected);
  const check = () => hindrance(given, saver, file);
  const change = saver.trigger(given.savePressed, given.save, file, check);
  const switching = saver.file !== null && saver.file !== file;
  if (saver.file !== null) {
    saver.sound(given.sound ?? null);
    if (change === "stop" || switching) saver.finish();
    else if (endingOf(file) === "mp4") saver.picture(given.image ?? null);
  }
  if (change === "stop" || change !== "start" && !switching) return;
  if (switching) {
    const reason = check();
    if (reason) throw new Error(reason);
  }
  const ending = endingOf(file), media = uses[ending], audio = media.includes("sound") && has("sound");
  const text = media.includes("data") ? written(ending, given.data) : undefined;
  saver.start(file, given.file?.trim() ? undefined : "file", audio);
  if (text !== undefined) saver.text(text);
  if (media.includes("image")) {
    const paper = ending === "png" || ending === "jpg" ? { sixteen: ending === "png" && given.depth === "16 bit", ppi: density(given.ppi) } : undefined;
    saver.picture(given.image ?? null, paper);
  }
  if (audio) saver.sound(given.sound ?? null);
  if (!lasts(ending)) saver.finish();
}

const width = 266, glass = width - 76, pitch = 27, height = 14 + pitch * endings.length, middle = height / 2;

export default node({
  name: "Save",
  saves: true,
  settings: {
    savePressed: setting(boolean(), false),
    depth: setting(choice("8 bit", "16 bit"), "8 bit"),
    ppi: setting(number({ min: 1, max: 65535, step: 1 }), null, "Pixels per inch on paper."),
  },
  inputs({ file }) {
    const wanted = !typeOf("file") && uses[endingOf(String(file))] || things;
    return {
      ...wanted.includes("image") && { image: input(optional(texture()), null, "The picture to save, or to film.") },
      ...wanted.includes("sound") && { sound: input(optional(sound()), null, "The sound to save, or to put in the film.") },
      ...wanted.includes("data") && { data: input(optional(union(any(), array(any()))), null, "The rows or values to save.") },
      save: input(optional(boolean()), null, "Saves when this turns on; a film or a sound records until it turns off."),
      file: input(address(endings.map(ending => "." + ending).join(), { save: true }), "", "The path of the file to write; its ending decides what is saved."),
    };
  },
  outputs: { savedFile: output(string(), "The path of the file, once it is written.") },
  execute(given) {
    const saver = openSaver();
    record(given, saver);
    const { seconds, busy, name, saved } = saver;
    return { savedFile: saved, seconds: seconds === null ? null : Math.floor(seconds), busy, name };
  },
  display(given, { savedFile, error, seconds = null, busy = false, name = null }) {
    const { file, savePressed, save } = given, chosen = endingOf(file), wired = has("file"), first = usual(has);
    const trouble = error && (wired || !file && !things.some(has) || uses[chosen]?.some(has));
    const on = seconds !== null, down = savePressed || save === true && !on && busy;
    const title = name ?? "", paper = chosen === "png" || chosen === "jpg";
    const panel = canvas(width, height, p => {
      p.rect(0, 0, glass, height, "glass");
      if (trouble) return void p.show(null, 0, 0, glass, height);
      if (on) {
        p.show(true, 12, middle - 24, 22, 32, { color: "fault" });
        p.show(seconds, 40, middle - 24, glass - 50, 32, asClock({ size: 22, color: "bright", align: "start" }));
        p.show(title, 13, middle + 10, glass - 26, 20, { size: 13, color: "cable" });
        return;
      }
      const ppi = density(given.ppi);
      if (paper && ppi && given.image) {
        const mm = (px: number) => Math.round(px * 25.4 / ppi * 10) / 10;
        const size = [mm(given.image.width) + " ×", mm(given.image.height) + " mm"];
        size.forEach((text, i) => p.show(text, glass + 6, middle + 43 + i * 16, 69, 16, { size: 12, color: "quiet" }));
      }
      endings.forEach((ending, i) => {
        const y = 7 + i * pitch, own = chosen === ending, color = own ? "cable" : "quiet";
        const done = own && endingOf(name) === ending && (busy || savedFile);
        const label = done ? busy ? "Saving" : title : uses[ending].map(named).join(" + ");
        p.show("." + ending, 14, y, 47, pitch, { align: "start", color, size: 14 });
        p.show(label, 64, y, glass - 76, pitch, { align: "start", size: 13, color: done ? busy ? "hand" : "bright" : own && error ? "fault" : color });
        if (!wired) p.rect(5, y, glass - 10, pitch, { cursor: "pointer", onPress: { file: `${stemOf(file)}.${ending}` } });
      });
    });
    const key = recordKey("save", width - 34, middle, on, down);
    rows.forEach((input, i) => { if (input in given) panel.ports({ input, at: (i + 0.5) / rows.length }); });
    const picker = filePicker({ hint: "Name, such as take.mp4", endings: [first, ...endings.filter(ending => ending !== first)] });
    return plate(panel.relative().child(key).ports({ output: "savedFile" }), field("file", picker),
      paper && row(chosen === "png" && field("depth", { label: "" }).width(132), field("ppi", { label: "PPI" }).width(chosen === "png" ? 127 : width)));
  },

  description: "Write a picture, film, sound or table to a file",
  tags: ["export", "file", "record", "write", "render", "mp4", "png", "jpeg", "print", "ppi", "16 bit", "hdr", "exr", "wav", "csv", "openexr", "json", "movie file out", "capture", "disk", "output", "take", "snapshot", "film", "video", "audio", "spreadsheet"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 2.4v8m-3.2-3L9 10.6l3.2-3.2"/><path d="M2.6 10.6v4.8h12.8v-4.8"/>
  </svg>`,
  accent: "#9bd3a6",
});
