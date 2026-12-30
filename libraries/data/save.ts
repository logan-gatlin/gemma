import { all, type Address, type Picture, type Range, type Sound, type Step, type Table } from "@gemma/core";
import { asClock, plugged, filePicker, mediaIn, recordKey, soon, saver as openSaver, internal, type Saver } from "@gemma/core/internal.ts";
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

type Target = Address<".png,.jpg,.exr,.mp4,.wav,.csv,.json", "save">;

interface Given extends Row<unknown> {
  readonly savePressed: boolean; readonly depth: string; readonly ppi: number | null;
}

function fileOf({ file }: Given, selected: boolean) {
  if (file?.trim() || plugged("file")) return file ?? "";
  return `take.${selected && plugged("image") ? "mp4" : usual(plugged)}`;
}

function hindrance(given: Given, saver: Saver, file: string) {
  const ending = endingOf(file), needed = uses[ending]?.[0];
  if (saver.selected && !lasts(ending)) return "The name has to end in .mp4 or .wav.";
  if (!given.file?.trim() && !things.some(plugged)) return "Connect a cable to Image, Sound or Data.";
  if (!file) return "Give the file a name first.";
  if (!needed) return "The name has to end in .png, .jpg, .exr, .mp4, .wav, .csv or .json.";
  if (given[needed] == null) {
    if (!plugged(needed)) return `Connect a cable to ${named(needed)}.`;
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
  const ending = endingOf(file), media = uses[ending], audio = media.includes("sound") && plugged("sound");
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

type Row<T> = {
  /** The picture to save, or to film. */
  image?: Picture | null;
  /** The sound to save, or to put in the film. */
  sound?: Sound | null;
  /** The rows or values to save. */
  data?: T | readonly (T | null)[] | null;
  /** Saves when this turns on; a film or a sound records until it turns off. */
  save?: boolean | null;
  /** The path of the file to write; its ending decides what is saved. */
  file: Target | null;
};

type Result = {
  /** The path of the file, once it is written. */
  savedFile: string | null;
};

export default class Save<T> {
  static meta = {
    name: "Save",
    description: "Write a picture, film, sound or table to a file",
    tags: ["export", "file", "record", "write", "render", "mp4", "png", "jpeg", "print", "ppi", "16 bit", "hdr", "exr", "wav", "csv", "openexr", "json", "movie file out", "capture", "disk", "output", "take", "snapshot", "film", "video", "audio", "spreadsheet"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M9 2.4v8m-3.2-3L9 10.6l3.2-3.2"/><path d="M2.6 10.6v4.8h12.8v-4.8"/>
    </svg>`,
    accent: "#9bd3a6",
  };
  static [internal] = { saves: true };
  pressed = new Set<number>();
  pending = new Set<number>();
  depth: "8 bit" | "16 bit" = "8 bit";
  ppi: Range<1, 65535> & Step<1> | null = null;
  file: Target = "";
  states: { seconds: number | null; busy: boolean; name: string | null; error: boolean }[] = [];

  execute(given: readonly Row<T>[]): Result[] {
    for (const set of [this.pressed, this.pending]) for (const index of set) if (index >= given.length) set.delete(index);
    this.states.length = given.length;
    return given.map((row, index) => {
      const saver = openSaver(index), state = this.states[index] ??= { seconds: null, busy: false, name: null, error: false };
      const held = this.pressed.has(index), pending = this.pending.delete(index);
      if (pending && !held) soon();
      state.error = true;
      record({ ...row, depth: this.depth, ppi: this.ppi, savePressed: held || pending }, saver);
      state.error = false;
      state.seconds = saver.seconds === null ? null : Math.floor(saver.seconds);
      state.busy = saver.busy;
      state.name = saver.name;
      return { savedFile: saver.saved };
    });
  }

  display(given: Row<T>) {
    const { outputs, index } = all<Save<T>>(), savedFile = outputs[index]?.savedFile;
    const { seconds = null, busy = false, name = null, error = false } = this.states[index] ?? {};
    const savePressed = this.pressed.has(index);
    const { file, save } = given, chosen = endingOf(file), wired = plugged("file"), first = usual(plugged);
    const trouble = error && (wired || !file && !things.some(plugged) || uses[chosen]?.some(plugged));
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
      const ppi = density(this.ppi);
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
    const key = recordKey("save", width - 34, middle, on, down, held => {
      if (held) {
        if (!this.pressed.has(index)) this.pending.add(index);
        this.pressed.add(index);
      } else this.pressed.delete(index);
    });
    rows.forEach((input, i) => panel.ports({ input, at: (i + 0.5) / rows.length }));
    if (!wired && uses[chosen]) for (const name of things) if (!uses[chosen].includes(name)) panel.hide(name);
    const picker = filePicker({ hint: "Name, such as take.mp4", endings: [first, ...endings.filter(ending => ending !== first)] });
    return plate(panel.relative().child(key).ports({ output: "savedFile" }), field("file", picker),
      paper && row(chosen === "png" && field("depth", { label: "" }).width(132), field("ppi", { label: "PPI" }).width(chosen === "png" ? 127 : width)));
  }
}
