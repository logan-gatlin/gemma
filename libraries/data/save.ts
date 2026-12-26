import { any, boolean, gp, input, instruments, node, output, sound, string, texture, ui, type Picture, type Saver, type Sound, type Table, optional, union, array, setting, typeOf, address } from "@gemma/core";
import { mediaIn, written } from "./formats.ts";

type Thing = "image" | "sound" | "data";
const uses: Table<readonly Thing[]> = { png: ["image"], jpg: ["image"], exr: ["image"], mp4: ["image", "sound"], wav: ["sound"], csv: ["data"], json: ["data"] }, things: readonly Thing[] = ["image", "sound", "data"];
const width = 246, pitch = instruments.jack, height = 4 * pitch, glass = width - 74, at = width - 34;
const endings = Object.keys(uses), rows = [...things, "save"];

const endingOf = (file: string | null) => /\.(\w+)$/.exec(file?.trim() ?? "")?.[1].toLowerCase() ?? "";
const lasts = (ending: string) => ending === "mp4" || ending === "wav";
const named = (thing: Thing) => thing[0].toUpperCase() + thing.slice(1);

const stemOf = (file: string | null) => file?.trim().replace(/\.\w+$/, "") || "take";

const usual = (has: (thing: Thing) => boolean) => has("image") ? has("sound") ? "mp4" : "png" : has("sound") ? "wav" : "json";

interface Given {
  readonly inputs: { readonly image?: Picture | null; readonly sound?: Sound | null; readonly data?: unknown; readonly save?: boolean | null; readonly file: string | null };
  readonly connected: readonly string[]; readonly saver: Saver;
}

function fileOf({ inputs, connected }: Given) {
  const file = inputs.file?.trim() ?? "", has = (thing: string) => connected.includes(thing);
  if (file || has("file")) return file;
  return `take.${usual(has)}`;
}

function hindrance(context: Given) {
  const { inputs, connected, saver } = context;
  if (!inputs.file?.trim() && !things.some(thing => connected.includes(thing))) return "Connect a cable to Image, Sound or Data.";
  const file = fileOf(context), ending = endingOf(file), needed = uses[ending]?.[0];
  if (!file) return "Give the file a name first.";
  if (!needed) return "The name has to end in .png, .jpg, .exr, .mp4, .wav, .csv or .json.";
  if (inputs[needed] == null) return connected.includes(needed) ? `There is no ${needed} yet.` : `Connect a cable to ${named(needed)}.`;
  const held = needed === "data" && mediaIn(inputs.data);
  if (held) return `The data holds ${held}, and a .${ending} file has no room for that.`;
  if (lasts(ending) && !saver.playing) return "Press play first. Films and sounds are recorded while the project plays.";
  return null;
}

function begin(context: Given) {
  const { inputs: { file: given, image, sound, data }, saver } = context, file = fileOf(context), ending = endingOf(file);
  const text = uses[ending].includes("data") ? written(ending, data) : null;
  saver.start(file, given?.trim() ? undefined : "file");
  if (text !== null) saver.text(text);
  if (uses[ending].includes("image")) saver.picture(image ?? null);
  if (uses[ending].includes("sound")) saver.sound(sound ?? null);
  if (!lasts(ending)) saver.finish();
}

const pitched = 24, rowAt = (i: number) => height / 2 + (i - (endings.length - 1) / 2) * pitched;

export default node({
  name: "Save",
  saves: true,
  types: {} as { report: { seconds: number | null; busy: boolean; name: string | null; saved: boolean } },
  settings: { savePressed: setting(boolean(), false) },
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
  execute(context) {
    const { inputs, config: { savePressed }, saver, report } = context;
    const key = saver.turned("key", savePressed), cable = saver.turned("save", inputs.save === true);
    if (saver.seconds !== null) {
      if (key || cable === false) saver.finish();
      else {
        saver.picture(inputs.image ?? null);
        saver.sound(inputs.sound ?? null);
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
    const { mint, red, amber, ivory, low } = instruments, middle = height / 2, file = ports.file, chosen = endingOf(file.value);
    const has = (thing: Thing) => !!ports[thing].connected, first = usual(has);
    const trouble = error && (file.connected || !file.value && !things.some(has) || uses[chosen]?.some(has));
    const panel = instruments.face(width, height, p => {
      p.well(0, 0, glass, height);
      if (trouble) instruments.complain(p, error, glass, height);
      else if (on) {
        p.lamp(true, 22, middle - 8, 5, red);
        p.text(instruments.clockText(seconds), 36, middle - 1, ivory, 22, "start", glass - 46);
        p.text(name ?? "", 16, middle + 22, mint, 13, "start", glass - 28);
      } else endings.forEach((ending, i) => {
        const y = rowAt(i), own = ending === chosen, done = own && endingOf(name) === ending && (busy || saved);
        p.text("." + ending, 16, y, own ? mint : low, 13, "start");
        if (done) p.text(busy ? "Saving" : name ?? "", 60, y, busy ? amber : ivory, 13, "start", glass - 72);
        else p.text(uses[ending].map(named).join(" + "), 60, y, own ? error ? red : mint : low, 13, "start");
      });
      instruments.recordKey(p, at, middle, on, savePressed || ports.save.value === true && !on && busy);
    });
    const press = instruments.recordSpot(at, middle).onPress(ui.hold("savePressed"));
    const kinds = trouble || on || file.connected ? [] : endings.map((ending, i) =>
      gp.div().absolute().left(6).top(rowAt(i) - pitched / 2).size(glass - 12, pitched).rounded(4)
        .hover(look => look.bg("#ffffff17")).cursor("pointer").onPress(ui.set("file", `${stemOf(file.value)}.${ending}`)));
    const face = ui.fixed(width, height, gp.div().relative().size(width, height).children([panel, ...kinds, press]));
    return [
      instruments.mount(face, Object.fromEntries(rows.map((row, i) => [row, (i + 0.5) * pitch]).reverse()), { savedFile: middle }),
      ui.textLine("file", { hint: "Name, such as take.mp4", press: ui.target("file", [first, ...endings.filter(ending => ending !== first)]) }),
    ];
  },

  description: "Write a picture, film, sound or table to a file",
  tags: ["export", "file", "record", "write", "render", "mp4", "png", "jpeg", "hdr", "exr", "wav", "csv", "openexr", "json", "movie file out", "capture", "disk", "output", "take", "snapshot", "film", "video", "audio", "spreadsheet"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 2.4v8m-3.2-3L9 10.6l3.2-3.2"/><path d="M2.6 10.6v4.8h12.8v-4.8"/>
  </svg>`,
  accent: "#9bd3a6",
});
