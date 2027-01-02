import type { Address, Mesh, Points, Vector3, Picture, Range, Sound, Step } from "@gemma/core";
import { asClock, plugged, fileKinds, filePicker, mediaIn, recordKey, soon, saver as openSaver, internal, type FileGroup, type FileKind, type Saver, type WriteJob } from "@gemma/core/internal.ts";
import { canvas, field, plate, row } from "@gemma/ui";
import type { Thing as SceneObject } from "@gemma/scene";
import { saveModel } from "@gemma/scene/model-save.ts";
import { saveCloud } from "@gemma/scene/cloud-save.ts";
import { drawing } from "./drawing.ts";

const things = ["image", "sound", "data", "model"] as const;
type Thing = typeof things[number];
type Shelf = FileGroup | "Sequence";
const needs: Record<Shelf, Thing> = { Images: "image", Films: "image", Sequence: "image", Sounds: "sound", Texts: "data", Drawings: "data", Models: "model", Scans: "model" };
const labels: Record<Shelf, string> = { Images: "Pictures", Films: "Films", Sequence: "Frames", Sounds: "Sound", Texts: "Data", Drawings: "Drawings", Models: "Models", Scans: "Scans" };
const kinds = fileKinds.filter(kind => kind.save);
const choices = (group: Shelf) => kinds.filter(kind => group === "Sequence" ? kind.sequence : kind.group === group);
const endingOf = (file?: string | null) => /\.(\w+)$/.exec(file?.trim() ?? "")?.[1].toLowerCase() ?? "";
const stemOf = (file?: string | null) => file?.trim().replace(/(?:[._ -]?%(?:25)?0?\d*d)?\.\w+$/, "") || "take";
const sequence = (file: string) => /%(?:25)?0?\d*d\.\w+$/i.test(file);
const shared = (ending: string) => choices("Images").some(kind => kind.names.includes(ending)) && choices("Films").some(kind => kind.names.includes(ending));
const lasts = (group?: Shelf) => group === "Films" || group === "Sequence" || group === "Sounds";
const scan = (value: unknown) => mediaIn(value, false) === "points";

function shelves(given: Partial<Row<unknown>>): Shelf[] {
  const result: Shelf[] = [];
  if (plugged("image")) {
    if (!plugged("sound")) result.push("Images");
    result.push("Films");
    if (!plugged("sound")) result.push("Sequence");
  } else if (plugged("sound")) result.push("Sounds");
  if (plugged("model")) result.push(scan(given.model) ? "Scans" : "Models");
  if (plugged("data")) result.push(drawing(given.data) ? "Drawings" : "Texts");
  return result;
}

function match(ending: string, given: Partial<Row<unknown>>, animated: boolean) {
  const matches = kinds.filter(kind => kind.names.includes(ending));
  if (matches.length < 2) return matches[0];
  const model = matches.some(kind => kind.group === "Models");
  const group = shared(ending) ? animated ? "Films" : "Images" : scan(given.model) && (model || !plugged("data")) ? "Scans" : model ? "Models" : "Texts";
  return matches.find(kind => kind.group === group);
}

type Target = Address<".png", "save">;

interface Options {
  readonly depth: string; readonly tiffDepth: string; readonly ppi: number | null; readonly quality: number; readonly webp: string;
  readonly animation: string; readonly mp4: string; readonly mov: string; readonly wave: string; readonly ogg: string; readonly m4a: string;
}

function hindrance(given: Row<unknown>, saver: Saver, file: string, kind?: FileKind, group?: Shelf) {
  if (saver.selected && !lasts(group)) return "Choose a film, a sequence of pictures or a sound to record.";
  if (!given.file.trim() && !things.some(plugged)) return "Connect a cable to Image, Sound, Model or Data.";
  if (!file) return "Give the file a name first.";
  if (!kind || !group) return "Choose a file type on the card or give the name a different ending.";
  const needed = needs[group];
  if (given[needed] === undefined) {
    if (!plugged(needed)) return `Connect a cable to ${needed[0].toUpperCase() + needed.slice(1)}.`;
    if (needed !== "sound" && !saver.selected) return `There is no ${needed} yet.`;
  }
  const held = needed === "data" && mediaIn(given.data);
  if (held) return `The data holds ${held === "texture" ? "a picture" : held === "sound" ? "a sound" : "a shape"}, and a .${endingOf(file)} file has no room for that.`;
  if (plugged("sound") && (kind.silent || group === "Sequence")) return "This recording has no sound. Disconnect Sound or choose a film with sound.";
  if (lasts(group) && !saver.playing) return "Press play first. Films and sounds are recorded while the project plays.";
  return null;
}

function codec(options: Options, kind: FileKind, group: Shelf) {
  if (group === "Sequence") return "sequence";
  if (group === "Films" && kind.silent) return "animated";
  switch (kind.names[0]) {
    case "wav": return options.wave.split(" ")[0].toLowerCase();
    case "mp4": return options.mp4.toLowerCase();
    case "mov": return options.mov.toLowerCase();
    case "ogg": return options.ogg.toLowerCase();
    case "m4a": return options.m4a.toLowerCase();
  }
}

function job(group: Shelf, given: Row<unknown>, ending: string): WriteJob | undefined {
  if (group === "Models") return saveModel(given.model);
  if (group === "Scans") return saveCloud(given.model, ending);
  if (group === "Drawings") return { writer: new URL("./write-svg.ts", import.meta.url), value: given.data };
  if (group === "Texts") return { writer: new URL("./write-data.ts", import.meta.url), value: given.data };
}

function record(given: Row<unknown>, options: Options, pressed: boolean, saver: Saver) {
  const first = saver.selected && plugged("image") ? "Films" : shelves(given)[0] ?? "Texts";
  const file = saver.selected && saver.file !== null ? saver.file : given.file.trim() || plugged("file") ? given.file : `take.${choices(first)[0].names[0]}`;
  const ending = endingOf(file), kind = match(ending, given, options.animation === "Animation" || saver.selected);
  const group = sequence(file) ? kind?.sequence ? "Sequence" : undefined : kind?.group;
  const check = () => hindrance(given, saver, file, kind, group);
  const change = saver.trigger(pressed, given.save, file, check);
  const switching = saver.file !== null && saver.file !== file;
  if (saver.file !== null) {
    saver.sound(given.sound ?? null);
    if (change === "stop" || switching) saver.finish();
    else if (group === "Films" || group === "Sequence") saver.picture(given.image ?? null);
  }
  if (change === "stop" || change !== "start" && !switching) return;
  if (switching) {
    const reason = check();
    if (reason) throw new Error(reason);
  }
  if (!kind || !group) return;
  const audio = group === "Sounds" || group === "Films" && !kind.silent && plugged("sound");
  const work = job(group, given, ending);
  saver.start(file, given.file.trim() ? undefined : "file", audio, codec(options, kind, group));
  if (work) saver.whole(new URL("./write-worker.ts", import.meta.url), work);
  if (needs[group] === "image") {
    const key = kind.names[0], depth = key === "tif" ? options.tiffDepth : options.depth;
    const quality = key === "jpg" || key === "avif" || key === "webp" && options.webp === "Smaller" ? Math.round(options.quality) : undefined;
    const ppi = options.ppi === null ? null : Math.round(options.ppi);
    const paper = group === "Images" && key !== "exr" ? { sixteen: depth === "16 bit", float: depth === "32 bit", quality, ppi } : undefined;
    saver.picture(given.image ?? null, paper);
  }
  if (audio) saver.sound(given.sound ?? null);
  if (!lasts(group)) saver.finish();
}

const width = 340, glass = width - 76, pitch = 27, height = 14 + pitch * 7, middle = height / 2;
const rows = [...things, "save"];

type Row<T> = {
  /** The picture to save, or to film. */
  image?: Picture;
  /** The sound to save, or to put in the film. */
  sound?: Sound;
  /** The rows or values to save. */
  data?: T;
  /** The mesh, object, list of objects or scan to save. */
  model?: Mesh | SceneObject | readonly SceneObject[] | Points<{ position: Vector3 }>;
  /** Saves when this turns on; a film or a sound records until it turns off. */
  save?: boolean;
  /** The path of the file to write; its ending decides what is saved. */
  file: Target;
};

type Result = {
  /** The path of the file, once it is written. */
  savedFile: string;
};

export default class Save<T> {
  static meta = {
    name: "Save",
    description: "Write a picture, film, sound, model, drawing or table to a file",
    tags: ["export", "file", "record", "write", "render", "mp4", "png", "jpeg", "print", "ppi", "16 bit", "hdr", "exr", "wav", "csv", "openexr", "json", "movie file out", "capture", "disk", "output", "take", "snapshot", "film", "video", "audio", "spreadsheet"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M9 2.4v8m-3.2-3L9 10.6l3.2-3.2"/><path d="M2.6 10.6v4.8h12.8v-4.8"/>
    </svg>`,
    accent: "#9bd3a6",
  };
  static [internal] = { saves: true, files: "Saved" };
  private pressed = false;
  private pending = false;
  depth: "8 bit" | "16 bit" = "8 bit";
  ppi: Range<1, 65535> & Step<1> | null = null;
  private shelf: Shelf | null = null;
  tiffDepth: "8 bit" | "16 bit" | "32 bit" = "16 bit";
  quality: Range<1, 100> & Step<1> = 95;
  webp: "Lossless" | "Smaller" = "Lossless";
  animation: "Still" | "Animation" = "Still";
  wave: "16 bit" | "24 bit" | "Float" = "24 bit";
  mp4: "H.264" | "AV1" = "H.264";
  mov: "ProRes" | "Hap" = "ProRes";
  ogg: "Vorbis" | "Opus" = "Vorbis";
  m4a: "AAC" | "ALAC" = "AAC";
  file: Target = "";
  private seconds: number | null = null;
  private audioFormat?: string;
  private busy = false;
  private name: string | null = null;
  private error = false;
  private remark: string | null = null;

  execute(row: Row<T>): Result | undefined {
    const saver = openSaver(), { pressed, pending } = this;
    this.pending = false;
    if (pending && !pressed) soon();
    this.error = true;
    record(row, this, pressed || pending, saver);
    this.error = false;
    this.seconds = saver.seconds === null ? null : Math.floor(saver.seconds);
    this.busy = saver.busy;
    this.name = saver.name;
    this.remark = saver.remark;
    this.audioFormat = saver.audioFormat;
    if (saver.saved !== null) return { savedFile: saver.saved };
  }

  display(given: Partial<Row<T>>, output?: Result) {
    const { seconds, busy, name, error, pressed } = this;
    const file = given.file ?? this.file, wired = plugged("file"), linked = shelves(given);
    const empty = linked.length === 0;
    const groups: Shelf[] = empty ? ["Images", "Films", "Sounds", "Models", "Scans", "Drawings", "Texts"] : linked;
    const available = (group: Shelf) => choices(group).filter(kind => !kind.silent || !plugged("sound"));
    const all = groups.flatMap(available), first = all[0]?.names[0] ?? "png";
    const ending = endingOf(file) || (!file && !empty ? first : ""), selected = match(ending, given, this.animation === "Animation");
    const key = selected?.names[0], current = sequence(file) ? "Sequence" : selected?.group;
    const silent = current === "Images" && plugged("image") && plugged("sound");
    const changed = !busy && this.remark && endingOf(name) === ending && current === "Images";
    const remark = [silent && "No sound", changed && (key === "gif" ? "Solid or clear pixels" : "Black background")].filter(Boolean).join(" · ");
    const on = seconds !== null, down = pressed || given.save === true && !on && busy;
    const title = name ?? "", page = this.shelf && groups.includes(this.shelf) ? this.shelf : null;
    const common = empty ? [] : groups.length > 1 ? [...available(groups[0]).slice(0, 4), ...available(groups[1]).slice(0, 1)] : all.slice(0, 6);
    if (silent && selected) common.splice(0, 0, selected);
    if (common.length > 6) common.length = 6;
    const more = groups.filter(group => empty || group === "Sequence" || available(group).some(kind => !common.includes(kind)));
    if (selected && all.includes(selected) && !empty && !common.includes(selected) && current !== "Sequence") common[common.length - 1] = selected;
    const paper = key === "png" || key === "jpg" || key === "tif";
    const panel = canvas(width, height, p => {
      p.rect(0, 0, glass, height, "glass");
      if (on) {
        p.show(true, 12, middle - 24, 22, 32, { color: "fault" });
        p.show(seconds, 40, middle - 24, glass - 50, 32, asClock({ size: 22, color: "bright", align: "start" }));
        p.show(title, 13, middle + 10, glass - 26, 20, { size: 13, color: "cable" });
        if (current === "Sounds" && this.audioFormat) p.show(this.audioFormat, 8, middle + 42, glass - 16, 18, { size: 12, color: "quiet" });
        if (current === "Sequence" && (key === "dpx" || key === "jpg")) p.show("Transparency becomes black", 8, middle + 42, glass - 16, 18, { size: 12, color: "quiet" });
        if (current === "Films") {
          const warning = key === "gif" ? "GIF keeps only solid or clear pixels" : !selected?.silent && key !== "mov" && key !== "webm" ? "Transparency becomes black" : "";
          if (warning) p.show(warning, 8, middle + 42, glass - 16, 18, { size: 12, color: "quiet" });
          p.show("Saving may continue after you stop", 8, middle + 61, glass - 16, 18, { size: 12, color: "quiet" });
        }
        return;
      }
      if (wired) {
        p.show(busy ? "Saving…" : title || file, 10, middle - 23, glass - 20, 23, { color: error ? "fault" : "bright" });
        p.show(remark || selected?.save || "Choose a file type", 10, middle, glass - 20, 23, { color: "quiet" });
        return;
      }
      if (paper && this.ppi && given.image) {
        const mm = (px: number) => Math.round(px * 254 / Math.round(this.ppi!)) / 10;
        const size = [mm(given.image.width) + " ×", mm(given.image.height) + " mm"];
        size.forEach((text, i) => p.show(text, glass + 6, middle + 43 + i * 16, 69, 16, { size: 12, color: "quiet" }));
      }
      const item = (kind: FileKind, group: Shelf, x: number, y: number, w: number, h: number) => {
        const own = current === group && selected === kind, color = own ? "cable" : "quiet";
        const done = own && endingOf(name) === ending && (busy || output?.savedFile);
        const ext = kind.names[0], caption = done ? busy ? "Saving…" : title : own && silent ? "Still picture" : kind.save;
        if (w === glass) {
          p.show("." + ext, 14, y, 71, h, { align: "start", color, size: 14 });
          const note = own && (silent || done) && remark;
          p.show(caption, 90, y, glass - 102, note ? h / 2 : h, { align: "start", size: 13, color: done ? busy ? "hand" : "bright" : own && error ? "fault" : color });
          if (note) p.show(note, 90, y + h / 2, glass - 102, h / 2, { align: "start", size: 11, color: "quiet" });
        } else {
          p.show("." + ext, x + 2, y, w - 4, 16, { color, size: 13 });
          p.show(kind.save, x + 2, y + 14, w - 4, h - 14, { color, size: 10 });
        }
        p.rect(x + 2, y, w - 4, h, { cursor: "pointer", onPress: () => {
          this.shelf = null;
          return { file: `${stemOf(file)}${group === "Sequence" ? ".%04d" : ""}.${ext}`, animation: group === "Films" ? "Animation" : "Still" };
        } });
      };
      if (page) {
        const entries = available(page), columns = entries.length > 12 ? 3 : entries.length > 6 ? 2 : 1;
        const w = glass / columns, h = Math.min(38, (height - 35) / Math.ceil(entries.length / columns));
        p.path("M20 8l-6 6 6 6", { stroke: "cable", width: 1.5 });
        p.show(page === "Sequence" ? "Numbered pictures" : labels[page], 28, 0, glass - 56, 27, { size: 13, color: "cable" });
        p.rect(0, 0, glass, 27, { cursor: "pointer", onPress: () => { this.shelf = null; } });
        p.path([[8, 27], [glass - 8, 27]], { stroke: "faint" });
        entries.forEach((kind, i) => item(kind, page, (i % columns) * w, 29 + Math.floor(i / columns) * h, w, h));
        return;
      }
      const h = Math.min(40, (height - 14 - (more.length && !empty ? pitch + 5 : 0)) / (empty ? groups : common).length);
      common.forEach((kind, i) => item(kind, kind.group, 0, 7 + i * h, glass, h));
      if (!more.length) return;
      if (!empty) p.path([[10, height - 38], [glass - 10, height - 38]], { stroke: "faint" });
      more.forEach((group, i) => {
        const w = empty ? glass : glass / more.length, x = empty ? 0 : i * w, y = empty ? 7 + i * pitch : height - 34;
        const color = current === group ? "cable" : "quiet";
        if (empty) {
          p.show(labels[group], 14, y, 90, pitch, { align: "start", color, size: 14 });
          p.show(available(group).slice(0, 3).map(k => k.names[0]).join("  "), 104, y, glass - 137, pitch, { align: "end", color, size: 12 });
        } else {
          const label = more.length === 1 ? "More formats" : labels[group];
          p.show(label, x + 4, y, w - 20, pitch, { color, size: 13 });
        }
        p.path(`M${x + w - 18} ${y + 9}l4 4-4 4`, { stroke: color, width: 1.5 });
        p.rect(x, y, w, pitch, { cursor: "pointer", onPress: () => { this.shelf = group; } });
      });
    });
    const button = recordKey("save", width - 34, middle, on, down, held => {
      if (held && !this.pressed) this.pending = true;
      this.pressed = held;
    });
    const visible = empty || wired ? rows : rows.filter(input => input === "save" || plugged(input) || input === "image" && plugged("sound") || input === "sound" && plugged("image"));
    for (const input of rows) if (!visible.includes(input)) panel.hide(input);
    visible.forEach((input, i) => panel.ports({ input, at: visible.length > 4 ? (7 + i * 47) / height : (i + 0.5) / visible.length }));
    const picker = filePicker({ hint: "Name, such as take." + first, endings: [...new Set(all.flatMap(kind => kind.names))] });
    const fields: string[] = [];
    if (key && shared(ending)) fields.push("animation");
    if (key && current === "Images") {
      if (["png", "jxl", "psd", "psb", "pam", "ppm", "pgm", "dds", "jp2"].includes(key)) fields.push("depth");
      if (key === "tif") fields.push("tiffDepth");
      if (key === "webp") fields.push("webp");
      if (key === "jpg" || key === "avif" || key === "webp" && this.webp === "Smaller") fields.push("quality");
      if (paper) fields.push("ppi");
    }
    if (key && ["mp4", "mov", "ogg", "m4a", "wav"].includes(key)) fields.push(key === "wav" ? "wave" : key);
    const size = (width - (fields.length - 1) * 7) / fields.length;
    return plate(panel.relative().child(button).ports({ output: "savedFile" }), field("file", picker),
      fields.length > 0 && row(...fields.map(name => field(name, { label: name === "ppi" ? "PPI" : name === "quality" ? "Quality" : "" }).width(size))));
  }
}
