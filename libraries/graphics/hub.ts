import { array, number, string, struct, type ValueOf } from "@gemma/core";
import { file as depth } from "./depth-model.ts";
import { folder, type Source } from "./onnx-files.ts";

export const tasks = {
  "automatic-speech-recognition": "Turn speech into text",
  "audio-classification": "Name what’s in a sound",
  "depth-estimation": "Find depth in a picture",
  "image-segmentation": "Make a foreground mask",
  "image-to-image": "Enlarge a picture",
  "object-detection": "Find objects in a picture",
  "image-classification": "Name what’s in a picture",
  "zero-shot-image-classification": "Match a picture to your words",
};
export type Task = keyof typeof tasks;
export const revision = struct({
  name: string(), commit: string(), task: string(), license: string(),
  files: array(struct({ name: string(), size: number(), hash: string() })),
});
export type Revision = ValueOf<typeof revision>;
export interface Offer { readonly pin?: Revision; readonly issue?: string; readonly alternative?: string; readonly retry?: boolean }

interface Remote { readonly rfilename: string; readonly size: number; readonly blobId: string; readonly lfs?: { readonly sha256: string } }
interface Repo {
  readonly id: string; readonly sha: string; readonly pipeline_tag?: string; readonly gated?: string | boolean;
  readonly cardData?: { readonly license?: string | string[]; readonly base_model?: string | string[] };
  readonly config?: { readonly architectures?: readonly string[]; readonly model_type?: string };
  readonly siblings: readonly Remote[];
}

const hub = "https://huggingface.co", git = /^[a-f0-9]{40}$/, sha = /^[a-f0-9]{64}$/;
const graph = /^(?:onnx\/)?[\w.-]+\.onnx$/;
const format = "Enter owner/name or a Hugging Face page.";
export const speech = "automatic-speech-recognition", sounds = "audio-classification";
export const listens = (task?: string) => task === speech || task === sounds;
const encoder = /^(?:onnx\/)?encoder_model(_quantized|_int8|_uint8|_fp16)?\.onnx$/;
function metadata(task: string, pair: boolean) {
  const files = ["config.json", "preprocessor_config.json"];
  if (pair || task === "zero-shot-image-classification") files.push("tokenizer.json", "tokenizer_config.json");
  if (task === speech) files.push(pair ? "generation_config.json" : "vocab.json");
  return files;
}
const bad = "The model details are incomplete. Choose it again.";
const base = /^[\w][\w.-]{0,95}\/[\w][\w.-]{0,95}$/;

export function nameOf(text: string) {
  const name = text.trim().replace(/^(?:https?:\/\/)?(?:www\.)?huggingface\.co\/(?:models\/)?/i, "").split(/[?#]/)[0].replace(/\/$/, "");
  return base.test(name) && !name.includes("..") && !name.includes("--") ? name : "";
}

export function licence(text: string): string {
  if (/\bnc\b|non[- ]?commercial|research[- ]only/i.test(text)) return "No commercial use";
  if (text.startsWith("base: ")) return "Base model  ·  " + licence(text.slice(6));
  if (text === "bsd-3-clause") return "BSD 3-Clause";
  if (text === "apache-2.0") return "Apache 2.0";
  return !text || text === "other" ? "Check license on Hugging Face" : text.toUpperCase();
}

export function sources(pin: Revision): Source[] {
  const { name, commit, task, files } = pin;
  const pair = task === speech && encoder.test(files[0]?.name);
  const settings = metadata(task, pair), graphs = pair ? 2 : 1;
  if (!name || nameOf(name) !== name || !git.test(commit) || !Object.hasOwn(tasks, task) || files.length !== settings.length + graphs) throw bad;
  if (pair && files[1].name !== files[0].name.replace("encoder_", "decoder_")) throw bad;
  return files.map(({ name: path, hash, size }, i) => {
    const json = i >= graphs;
    if (!(json ? path === settings[i - graphs] : graph.test(path)) || !Number.isSafeInteger(size) || size < 1 || json && size > 16e6 || !sha.test(hash) && !git.test(hash)) throw bad;
    if (!i && hash === depth.sha256 && size === depth.size) return depth;
    return { resume: true, url: `${hub}/${name}/resolve/${commit}/${path}`, size,
      file: folder("models", `hf-${hash}.${json ? "json" : "onnx"}`), ...sha.test(hash) ? { sha256: hash } : { blob: hash } };
  });
}

function selected(repo: Repo, limit: number): Offer {
  const { id: name, sha: commit, siblings, cardData, config } = repo;
  if (repo.gated) return { issue: "This model needs an agreement on Hugging Face." };
  const task = repo.pipeline_tag ?? (config?.architectures?.some(type => type.includes("ForImageClassification")) ? "image-classification" : "");
  const pair = task === speech && config?.model_type === "whisper";
  const formats = listens(task) ? ["model_quantized", "model_int8", "model_uint8", "model", "model_fp16"] : ["model", "model_quantized", "model_int8", "model_uint8", "model_fp16"];
  const rank = (file: Remote) => {
    if (file.lfs?.sha256 === depth.sha256) return -1;
    const stem = file.rfilename.replace(/^onnx\//, "").slice(0, -5);
    const index = formats.indexOf(pair ? stem.replace(/^encoder_/, "") : stem);
    return index < 0 ? Infinity : index;
  };
  const split = new Set(siblings.flatMap(({ rfilename }) => {
    const suffix = /(?:\.onnx)?[._]data(?:[._-]?\d+)?$/.exec(rfilename);
    return suffix ? [rfilename.slice(0, suffix.index) + ".onnx"] : [];
  }));
  const nets = siblings.filter(file => graph.test(file.rfilename) && !split.has(file.rfilename));
  const candidates = nets.filter(file => pair ? encoder.test(file.rfilename) : nets.length === 1 || Number.isFinite(rank(file))).sort((a, b) => rank(a) - rank(b));
  const groups = candidates.flatMap(model => {
    if (!pair) return [[model]];
    const decoder = nets.find(file => file.rfilename === model.rfilename.replace("encoder_", "decoder_"));
    return decoder ? [[model, decoder]] : [];
  });
  const model = listens(task) ? groups[0] : groups.find(files => files.reduce((size, file) => size + file.size, 0) <= limit) ?? groups[0];
  if (pair && !model) return { issue: "This Whisper model needs separate ONNX encoder and decoder files." };
  if (!model) return { issue: "There’s no single ONNX model to use here." };
  if (task === speech && !pair && !config?.architectures?.some(type => type.endsWith("ForCTC"))) return { issue: "Choose a Whisper or CTC model for speech." };
  if (task === sounds && config?.model_type !== "audio-spectrogram-transformer" &&
      !config?.architectures?.some(type => /^(Wav2Vec2|Hubert|WavLM|Data2VecAudio)ForSequenceClassification$/.test(type))) return { issue: "Choose an AST or Wav2Vec2 model to name sounds." };
  if (task === "image-to-image" && config?.model_type !== "swin2sr") return { issue: "Choose a Swin2SR model to enlarge pictures." };
  if (task === "zero-shot-image-classification" && config?.model_type !== "clip") return { issue: "Choose a CLIP model to match words." };
  if (task === "image-segmentation" && config?.model_type !== "modnet") return { issue: "Choose a MODNet model to make a mask." };
  if (task === "object-detection" && !["yolos", "detr"].includes(config?.model_type ?? "")) return { issue: "Choose a YOLOS or DETR model to find objects." };
  if (!Object.hasOwn(tasks, task)) return { issue: "Gemma can’t run this kind of model yet." };
  const files = [...model, ...metadata(task, pair).map(name => siblings.find(s => s.rfilename === name))];
  const license = [cardData?.license ?? ""].flat().join(", ");
  if (files.some(file => !file)) return { issue: listens(task) ? "This model lacks sound or text settings." : "This model lacks picture or text settings." };
  const pin = { name, commit, task, license, files: files.flatMap(file => file ? [{ name: file.rfilename, hash: file.lfs?.sha256 ?? file.blobId, size: file.size }] : []) };
  sources(pin);
  return { pin };
}

async function details(name: string, signal: AbortSignal): Promise<Repo | null> {
  const response = await fetch(`${hub}/api/models/${name}?blobs=true`, { signal });
  if ([401, 403, 404].includes(response.status)) return null;
  if (!response.ok || !response.body) throw Error();
  const chunks = [];
  let size = 0;
  for await (const block of response.body) {
    if ((size += block.length) > 4e6) throw bad;
    chunks.push(block);
  }
  return JSON.parse(Buffer.concat(chunks).toString());
}

export async function lookup(text: string, limit = 1 << 30, cancelled?: AbortSignal): Promise<Offer> {
  const name = nameOf(text);
  if (!name) return { issue: format };
  try {
    const timeout = AbortSignal.timeout(12_000), signal = cancelled ? AbortSignal.any([timeout, cancelled]) : timeout;
    const repo = await details(name, signal);
    if (!repo) return { issue: "No public model found under this name.", retry: true };
    const offer = selected(repo, limit);
    if (offer.pin && listens(offer.pin.task) && !offer.pin.license && /^(Xenova|onnx-community)\//i.test(name)) {
      const [source, more] = [repo.cardData?.base_model ?? []].flat();
      const base = source && !more && nameOf(source) === source ? await details(source, signal).catch(() => null) : null;
      const license = base?.cardData?.license;
      if (license) return { pin: { ...offer.pin, license: "base: " + [license].flat().join(", ") } };
    }
    if (offer.pin || repo.gated || /^(Xenova|onnx-community)\//i.test(name)) return offer;
    const short = name.split("/")[1];
    const copies = [`onnx-community/${short}-ONNX`, `onnx-community/${short}`, `Xenova/${short}`];
    if (listens(repo.pipeline_tag)) copies.reverse();
    const alternatives = await Promise.all(copies.filter(id => nameOf(id)).map(id => details(id, signal).catch(() => null)));
    const copy = alternatives.find(other => other && [other.cardData?.base_model ?? []].flat().some(id => id.toLowerCase() === name.toLowerCase()) && selected(other, limit).pin);
    return { ...offer, ...copy && { alternative: copy.id } };
  } catch (error) {
    return { issue: typeof error === "string" ? error : "Couldn’t reach Hugging Face.", retry: true };
  }
}
