import { all, signal, warn, type Handler, type Percent, type Picture, type Seconds, type Sets, type Sound, type Vector2 } from "@gemma/core";
import { internal, keysOf, kindOf, plugged, reported, runOnPress } from "@gemma/core/internal.ts";
import { canvas, plate, type Pen } from "@gemma/ui";
import { licence, listens, nameOf, sounds, sources, speech, tasks, type Revision, type Task } from "./hub.ts";
import { run, tooLarge, type Given, type Seen } from "./hub-run.ts";
import { megabytes } from "./onnx-files.ts";
import { missing, parts } from "./onnx-runtime.ts";
import { progressBar } from "./model-card.ts";

const width = 322;
const web = "Runs locally  ·  Unavailable in web exports";
const match = "zero-shot-image-classification";
export type Row = {
  /** The picture for the model to look at. */
  image: Picture | null;
  /** The sound for the model to listen to. */
  sound: Sound | null;
  /** Words or phrases to compare with the picture, separated by commas or supplied as a list. */
  words: readonly (string | null)[] | null;
};

type Result = {
  /** The transcript so far, with the last phrase still open to change. */
  text: string | null;
  /** The words or phrases in order, one per time range. */
  pieces: readonly string[] | null;
  /** When each piece starts, in seconds from the start of the project. */
  starts: readonly Seconds[] | null;
  /** When each piece ends, in seconds from the start of the project. */
  ends: readonly Seconds[] | null;
  /** Relative depth with near parts white and far parts black. */
  depth: Picture | null;
  /** The foreground in white on a black background. */
  mask: Picture | null;
  /** The picture at the model’s higher resolution. */
  enlarged: Picture | null;
  /** The matches in order of confidence, or in the order of the words you gave. */
  names: readonly string[] | null;
  /** How sure the model is of each name, from 0 to 1. */
  scores: readonly Percent[] | null;
  /** The centers in pixels right of and above the middle of the picture. */
  positions: readonly Vector2[] | null;
  /** How wide each box is, in pixels. */
  widths: readonly number[] | null;
  /** How tall each box is, in pixels. */
  heights: readonly number[] | null;
  /** The original picture these boxes belong to, without any marks. */
  picture: Picture | null;
};

const empty: Result = {
  text: null, pieces: null, starts: null, ends: null, depth: null, mask: null, enlarged: null,
  names: null, scores: null, positions: null, widths: null, heights: null, picture: null,
};

function ports(task?: string): (keyof Result)[] {
  if (!task) return [];
  if (task === speech) return ["text", "pieces", "starts", "ends"];
  if (task === "depth-estimation") return ["depth"];
  if (task === "image-segmentation") return ["mask"];
  if (task === "image-to-image") return ["enlarged"];
  if (task === "object-detection") return ["names", "scores", "positions", "widths", "heights", "picture"];
  return ["names", "scores"];
}

function boxes(p: Pen, { picture, names, scores, positions, widths, heights }: Seen, height: number) {
  const frame = p.show(picture, 5, 5, width - 10, height - 10);
  if (!positions || !widths || !heights || !names || !scores) return;
  const [left, top, wide, high] = frame.box, dark = "#071417e0";
  p.rect(left, top, wide, high, {}, () => {
    for (let i = positions.length - 1; i >= 0; i--) {
      const [x, y] = frame.at(positions[i]), w = widths[i] * frame.scale, h = heights[i] * frame.scale;
      const u = x - w / 2, v = y - h / 2;
      p.rect(u, v, w, h, { stroke: dark, width: 3 });
      p.rect(u, v, w, h, { stroke: "cable", width: 1.5 });
      const text = names[i] + " " + Math.round(100 * scores[i]) + "%", size = Math.min(wide, 10 + text.length * 6.6);
      p.show(text, Math.max(left, Math.min(left + wide - size, u)), Math.max(top, v - 19), size, 19, { fill: dark, color: "cable", size: 12 });
    }
  });
}

const choose = (model: string) => ({ model, revision: undefined });

function bars(p: Pen, task: Task, names: readonly string[], scores: readonly number[]) {
  names.map((_, i) => i).sort((a, b) => scores[b] - scores[a]).slice(0, 5).forEach((index, i) => {
    const y = (task === sounds ? 32 : 6) + i * 36, score = scores[index], name = names[index];
    p.show(task === match ? name : name.split(",")[0].replaceAll("_", " "), 13, y, width - 92, 23, { align: "start", color: "cable", size: 14 });
    p.show((100 * score).toFixed(1) + "%", width - 76, y, 63, 23, { align: "end", color: "quiet", size: 13 });
    p.rect(13, y + 25, width - 26, 4, { fill: "faint", radius: 2 });
    if (score) p.rect(13, y + 25, (width - 26) * score, 4, { fill: "hand", radius: 2 });
  });
}

function captions(p: Pen, { text = "", partial = "", pieces, starts, ends }: Seen) {
  const fixed = text?.slice(0, text.length - (partial?.length ?? 0)).trim() ?? "";
  const recent = (s: string) => s.length > 68 ? "…" + s.slice(-65).replace(/^\S{0,10}\s/, "") : s;
  const line = (s: string, y: number, color: string) => p.show(recent(s), 13, y, width - 26, 56, { align: "start", size: 17, color });
  if (fixed) line(fixed, 31, "cable");
  if (partial) line(partial, fixed ? 87 : 42, "hand");
  if (!text) p.show("Waiting for speech", 0, 66, width, 40, { size: 16, color: "quiet" });
  const i = (pieces?.length ?? 0) - 1;
  if (pieces && i >= 0 && starts && ends) {
    p.rect(13, 149, width - 26, 1, "faint");
    p.show(pieces[i], 13, 155, width - 164, 29, { align: "start", color: "cable", size: 14 });
    p.show(`${starts[i].toFixed(2)} – ${ends[i].toFixed(2)} s`, width - 151, 155, 138, 29, { align: "end", size: 13, color: "quiet" });
  }
}

export function face({ model, revision, image, words, sound }: Given, last: Seen, absent = missing) {
  const same = last.model === model && last.revision?.commit === revision?.commit;
  const { offer, progress, error, names, scores, depth, mask, enlarged } = same ? last : {} as Seen;
  const pin = revision ?? offer?.pin, files = pin && absent(sources(pin)), task = pin?.task as Task;
  const result = depth ?? mask ?? enlarged;
  const audio = listens(revision?.task), connected = audio ? sound || plugged("sound") : image;
  const height = revision?.task === "object-detection" ? 298 : revision?.task === sounds ? 220 : 194;
  const field = canvas(width, 36, p => {
    p.show(model, 0, 0, width, 36, { type: kindOf("model"), hint: "Paste a Hugging Face link or owner/name", align: "start", size: 14, fill: "paper",
      onPress: ({ value }) => {
        const next = nameOf(value) || value.trim();
        return next === model ? { model } : choose(next);
      } });
  });
  const view = canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    const line = (text: string, y: number, size = 14, color = "quiet") => p.show(text, 10, y, width - 20, 24, { size, color });
    const button = (text: string, onPress: Sets | Handler) => p.show(text, 8, height - 46, width - 16, 38, { fill: "key", onPress });
    if (error || offer?.issue) {
      p.show(error ?? offer!.issue!, 12, 21, width - 24, 105, { size: 13, color: "hand" });
      if (offer?.alternative) button("Use " + offer.alternative, choose(offer.alternative));
      else if (error || offer?.retry) button("Try again", {});
    } else if (!model) {
      line("Choose a picture or sound model", 43, 17, "cable");
      line(web, 74, 13);
      button("Try MobileNet V4", choose("onnx-community/mobilenetv4s-webnn"));
    } else if (!pin || !files) line(progress?.stage ?? "Looking on Hugging Face", 78, 14, "hand");
    else if (!revision || files.length || progress && !connected) {
      line(tasks[task], 12, 17, "cable");
      line(`${pin.name.split("/")[0]}  ·  ${megabytes(pin.files).toFixed(1)} MB`, 40);
      line(licence(pin.license), 64, 13, /commercial/.test(licence(pin.license)) ? "hand" : "quiet");
      line(web, 95, 13);
      if (progress) progressBar(p, width, height - 47, progress);
      else if (files.length && tooLarge(pin)) line("Too large for the graphics memory available.", 148, 13, "hand");
      else button(files.length ? `Download ${megabytes(files).toFixed(1)} MB${files.some(file => file.file.endsWith(".tgz")) ? " with runtime" : ""}` : "Use model", revision ? {} : () => { runOnPress(); return { revision: pin }; });
    } else if (!connected) {
      line(tasks[task], 48, 17, "cable");
      line(audio ? "Connect a sound" : "Connect a picture", 84);
      line(web, 151, 13);
    } else if (task === match && !words?.length) line("Type words separated by commas", 78);
    else if (result) p.show(result, 5, 5, width - 10, height - 10);
    else if (audio) {
      const status = same && last.status || "Listening";
      p.show(task === speech ? last.partial ? "Draft" : "Speech to text" : "Sound", 13, 6, 139, 24, { align: "start", size: 13, color: last.partial ? "hand" : "quiet" });
      p.show(status, 152, 6, width - 165, 24, { align: "end", size: 13, color: /behind|Missed/.test(status) ? "hand" : "quiet" });
      if (task === speech) return captions(p, same ? last : {});
      if (!names?.length || !scores) line("Waiting for sound", 88);
      else bars(p, task, names, scores);
    } else if (!names || !scores) line("Looking at the picture", 78, 14, "hand");
    else if (task === "object-detection") boxes(p, last, height);
    else bars(p, task, names, scores);
  }).ports({ input: audio ? "sound" : "image" });
  const sockets = ports(revision?.task);
  view.hide(audio ? "image" : "sound");
  for (const name of keysOf(empty)) if (!sockets.includes(name)) view.hide(name);
  const screen = sockets.reduce((box, output, i) => box.ports({ output, label: output === "picture" ? "Original" : undefined, at: (i + 0.5) / sockets.length }), view);
  if (revision?.task !== match) return plate(field, screen.hide("words"));
  const wired = plugged("words");
  const list = canvas(width, 34, p => {
    p.show(words?.join(", ") ?? "", 0, 0, width, 34, { align: "start", size: 14, fill: "paper", ...!wired && {
      type: kindOf("words")?.items, hint: "Words separated by commas", onPress: ({ value }) => ({ words: String(value).split(",").map(word => word.trim()).filter(Boolean) }),
    } });
  }).ports({ input: "words" });
  return plate(field, list, screen);
}

export default class HuggingFace {
  static meta = {
    name: "Hugging Face",
    description: "Run a Hugging Face model to transcribe speech, identify sounds or analyze a picture",
    tags: ["speech to text", "whisper", "ctc", "subtitles", "audio classification", "machine learning", "zero shot", "clip", "words", "segment", "foreground", "mask", "depth", "super resolution", "upscale", "ai", "onnx", "image classification", "object detection", "bounding boxes", "huggingface", "labels", "recognition"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
      <rect x="2" y="2" width="14" height="14" rx="4"/><path d="M5 7l2-1m4 0 2 1M6 10q3 5 6 0"/>
    </svg>`,
    accent: "#ffd166",
  };
  static [internal] = { downloads: () => parts([]) };
  words = ["cat", "person", "blue sky"];
  model = "";
  revision: Revision | null = null;
  protected history: Seen[] = [];
  private batch = 0;

  protected selected() {
    return this.revision;
  }

  async infer(given: Given, prior: Seen): Promise<Seen | undefined> {
    return run(given, prior);
  }

  async execute(given: readonly Row[]): Promise<Result[]> {
    const { model, history } = this, revision = this.selected(), task = revision?.task, keys = ports(task);
    const batch = ++this.batch, active = signal();
    const answers = await Promise.allSettled(given.map(({ sound, image, words }, i) => {
      const input = listens(task) ? { sound } : { image, ...task === match && { words } };
      return this.infer({ ...input, model, revision }, history[i] ?? {});
    }));
    if (active.aborted || batch !== this.batch) return [];
    this.history = answers.map((answer, i) => {
      const seen = answer.status === "fulfilled" ? { ...history[i], ...answer.value, model, revision }
        : { model, revision, error: String(answer.reason) };
      if (seen.error) warn(`Item ${i + 1}: ${seen.error}`);
      return seen;
    });
    return this.history.map(seen => ({ ...empty, ...Object.fromEntries(keys.map(key => [key, seen[key] ?? null])) }));
  }

  display(given: Row) {
    return face({ ...given, model: this.model, revision: this.selected() }, { ...this.history[all<HuggingFace>().index], ...reported() });
  }
}
