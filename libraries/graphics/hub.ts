import { array, number, string, struct, type ValueOf } from "@gemma/core";
import { file as depth } from "./depth-model.ts";
import { folder, type Source } from "./onnx-files.ts";

export const tasks = {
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
const picture = ["config.json", "preprocessor_config.json"];
const metadata = (task: string) => task === "zero-shot-image-classification" ? [...picture, "tokenizer.json", "tokenizer_config.json"] : picture;
const bad = "The model details are incomplete. Choose it again.";
const base = /^[\w][\w.-]{0,95}\/[\w][\w.-]{0,95}$/;

export function nameOf(text: string) {
  const name = text.trim().replace(/^(?:https?:\/\/)?(?:www\.)?huggingface\.co\/(?:models\/)?/i, "").split(/[?#]/)[0].replace(/\/$/, "");
  return base.test(name) && !name.includes("..") && !name.includes("--") ? name : "";
}

export function licence(text: string) {
  if (/\bnc\b|non[- ]?commercial|research[- ]only/i.test(text)) return "No commercial use";
  if (text === "apache-2.0") return "Apache 2.0";
  return !text || text === "other" ? "Check license on Hugging Face" : text.toUpperCase();
}

export function sources(pin: Revision): Source[] {
  const { name, commit, task, files } = pin;
  const settings = metadata(task);
  if (!name || nameOf(name) !== name || !git.test(commit) || !Object.hasOwn(tasks, task) || files.length !== settings.length + 1) throw bad;
  return files.map(({ name: path, hash, size }, i) => {
    if (!(i ? path === settings[i - 1] : graph.test(path)) || !Number.isSafeInteger(size) || size < 1 || i && size > 16e6 || !sha.test(hash) && !git.test(hash)) throw bad;
    if (!i && hash === depth.sha256 && size === depth.size) return depth;
    return { resume: true, url: `${hub}/${name}/resolve/${commit}/${path}`, size,
      file: folder("models", `hf-${hash}.${i ? "json" : "onnx"}`), ...sha.test(hash) ? { sha256: hash } : { blob: hash } };
  });
}

function selected(repo: Repo, limit: number): Offer {
  const { id: name, sha: commit, siblings, cardData, config } = repo;
  if (repo.gated) return { issue: "This model needs an agreement on Hugging Face." };
  const task = repo.pipeline_tag ?? (config?.architectures?.some(type => type.includes("ForImageClassification")) ? "image-classification" : "");
  const formats = ["model", "model_quantized", "model_int8", "model_uint8", "model_fp16"];
  const rank = (file: Remote) => {
    if (file.lfs?.sha256 === depth.sha256) return -1;
    const index = formats.indexOf(file.rfilename.replace(/^onnx\//, "").slice(0, -5));
    return index < 0 ? Infinity : index;
  };
  const split = new Set(siblings.flatMap(({ rfilename }) => {
    const suffix = /(?:\.onnx)?[._]data(?:[._-]?\d+)?$/.exec(rfilename);
    return suffix ? [rfilename.slice(0, suffix.index) + ".onnx"] : [];
  }));
  const nets = siblings.filter(file => graph.test(file.rfilename) && !split.has(file.rfilename));
  const candidates = nets.filter(file => nets.length === 1 || Number.isFinite(rank(file))).sort((a, b) => rank(a) - rank(b));
  const model = candidates.find(file => file.size <= limit) ?? candidates[0];
  if (!model) return { issue: "There’s no single ONNX model to use here." };
  if (task === "image-to-image" && config?.model_type !== "swin2sr") return { issue: "Choose a Swin2SR model to enlarge pictures." };
  if (task === "zero-shot-image-classification" && config?.model_type !== "clip") return { issue: "Choose a CLIP model to match words." };
  if (task === "image-segmentation" && config?.model_type !== "modnet") return { issue: "Choose a MODNet model to make a mask." };
  if (task === "object-detection" && !["yolos", "detr"].includes(config?.model_type ?? "")) return { issue: "Choose a YOLOS or DETR model to find objects." };
  if (!Object.hasOwn(tasks, task)) return { issue: "Gemma can’t run this kind of model yet." };
  const files = [model, ...metadata(task).map(name => siblings.find(s => s.rfilename === name))];
  const license = [cardData?.license ?? ""].flat().join(", ");
  if (files.some(file => !file)) return { issue: "This model lacks picture or text settings." };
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
    if (offer.pin || repo.gated || /^(Xenova|onnx-community)\//i.test(name)) return offer;
    const short = name.split("/")[1];
    const copies = [`onnx-community/${short}-ONNX`, `onnx-community/${short}`, `Xenova/${short}`];
    const alternatives = await Promise.all(copies.filter(id => nameOf(id)).map(id => details(id, signal).catch(() => null)));
    const copy = alternatives.find(other => other && [other.cardData?.base_model ?? []].flat().some(id => id.toLowerCase() === name.toLowerCase()) && selected(other, limit).pin);
    return { ...offer, ...copy && { alternative: copy.id } };
  } catch (error) {
    return { issue: typeof error === "string" ? error : "Couldn’t reach Hugging Face.", retry: true };
  }
}
