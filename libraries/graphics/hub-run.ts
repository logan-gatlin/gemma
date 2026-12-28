import { dense, signal, type Picture, type Sound, type Vector2 } from "@gemma/core";
import { again, equalValues, exporting, plugged, soon, soundKey, soundSpan, ticking } from "@gemma/core/internal.ts";
import { listens, lookup, sources, speech, type Offer, type Revision } from "./hub.ts";
import type { Clip, Heard } from "./hub-hear.ts";
import { Listener } from "./hub-listen.ts";
import type { Order, Result } from "./hub-model.ts";
import { service } from "./onnx-helper.ts";
import { missing, obtain } from "./onnx-runtime.ts";
import { budget, pixelsAs } from "./pass.ts";
import { told, type Progress, type Working } from "./model-card.ts";

export interface Given {
  readonly model: string; readonly revision: Revision | null; readonly image?: Picture | null; readonly sound?: Sound | null;
  readonly words?: readonly (string | null)[] | null;
}
export interface Seen extends Working {
  readonly model?: string; readonly revision?: Revision | null; readonly offer?: Offer | null;
  readonly attempt?: number; readonly pending?: string | null; readonly asked?: Picture | null;
  readonly askedWords?: readonly string[] | null;
  readonly depth?: Picture | null; readonly mask?: Picture | null; readonly enlarged?: Picture | null;
  readonly picture?: Picture | null; readonly positions?: readonly Vector2[] | null;
  readonly widths?: readonly number[] | null; readonly heights?: readonly number[] | null;
  readonly names?: readonly string[] | null; readonly scores?: readonly number[] | null;
  readonly stream?: (() => Listener) | null;
  readonly status?: string | null; readonly partial?: string | null; readonly text?: string | null;
  readonly pieces?: readonly string[] | null; readonly starts?: readonly number[] | null; readonly ends?: readonly number[] | null;
}

interface Work<T> { readonly done: Promise<void>; result?: T; fault?: string }
interface Choice {
  readonly key: string;
  readonly controller: AbortController;
  attempt: number;
  offer?: Work<Offer>;
  download?: Work<void>;
  progress?: Progress;
}
const infer = service<Omit<Order, "gpu">, Result>(new URL("./hub-job.ts", import.meta.url), "Gemma can’t use this ONNX model for this task.");
const listen = service<Clip, Heard>(new URL("./hub-hear-job.ts", import.meta.url), "Gemma can’t use this ONNX model for sound.");
const capacity = () => (budget.card - budget.taken) / 2;
export const tooLarge = (pin: Revision) => !listens(pin.task) && pin.files[0].size > capacity();
const empty = { depth: null, mask: null, enlarged: null, names: null, scores: null, picture: null, positions: null, widths: null, heights: null, asked: null, askedWords: null, pending: null, progress: null, offer: null, error: null,
  text: null, pieces: null, starts: null, ends: null, status: null, partial: null, stream: null };
const idle = { stage: "Looking at the picture" };
const waiting = new Map<string, number>(), jobs = new Map<string, Work<Result>>();
let choice: Choice | undefined, busy = false;
let listeningNow: Listener | undefined;

function stop(listener?: Listener) {
  if (!listener) return;
  waiting.delete(listener.id);
  if (listeningNow === listener) {
    listeningNow = undefined;
    listen.cancel();
  }
}

function begin<T>(promise: Promise<T>) {
  const job: Work<T> = { done: promise.then(result => { job.result = result; }, error => { job.fault = String(error); }) };
  return job;
}

function select(key: string) {
  if (choice?.key !== key || choice.controller.signal.aborted) {
    stop(listeningNow);
    choice?.controller.abort();
    waiting.clear();
    jobs.clear();
    choice = { key, controller: new AbortController(), attempt: 0 };
  }
  return choice;
}

function forget(key: string) {
  waiting.delete(key);
  jobs.delete(key);
}

function next(key: string) {
  const now = performance.now();
  waiting.set(key, now);
  if (busy || listeningNow) return false;
  for (const [first, seen] of waiting) {
    if (first === key) break;
    if (now - seen < 1000) return false;
    waiting.delete(first);
  }
  waiting.delete(key);
  return true;
}

async function download(current: Choice, pin: Revision, hold: boolean) {
  const stopped = current.controller.signal;
  const cancelled = () => current.controller.abort();
  const owner = hold ? signal() : undefined;
  owner?.addEventListener("abort", cancelled);
  try {
    await obtain(sources(pin), (stage, done, total) => {
      current.progress = { stage, done, total };
      if (hold) told(current.progress);
    }, stopped);
  } finally {
    owner?.removeEventListener("abort", cancelled);
  }
}

const graph = (pin?: Revision | null) => pin && pin.commit + pin.files[0].hash;

async function listening(pin: Revision, block: Sound | null, previous: Seen["stream"], film: boolean, fresh: boolean) {
  const before = previous?.();
  const connected = block || plugged("sound");
  const { first, count, last } = soundSpan(16000), source = soundKey("sound");
  const keep = connected && !fresh && before && before.source === source && before.exact === film && !before.rewound(first);
  if (!keep) stop(before);
  if (!connected) return empty;
  const listener = keep ? before : new Listener(source, film, pin.task === speech);
  const result = await listener.update(block, first, count, () => next(listener.id), samples => {
    if (!film) listeningNow = listener;
    return listen({ pin, samples }, pin.files[0].hash, false).finally(() => {
      if (listeningNow === listener) listeningNow = undefined;
    });
  }, film && last);
  soon();
  return { ...empty, ...result, stream: keep ? previous : () => listener };
}

export async function run({ model, revision, image, words: given, sound }: Given, last: Seen) {
  const current = select(model + ":" + (graph(revision) ?? ""));
  if (!model) return empty;
  if (!Reflect.has(globalThis, Symbol.for("gemma.program"))) throw "Hugging Face models can’t run in web exports.";
  const pressed = again(), film = exporting(), hold = film || !ticking() && !listens(revision?.task);
  const changed = last.model !== model || graph(last.revision) !== graph(revision);
  const fresh = pressed || changed, retry = pressed && !changed && current.attempt === last.attempt;
  if (!revision) {
    if (film) throw "Choose and download a model on the Hugging Face card first.";
    if (!fresh && last.offer && last.attempt === current.attempt) return;
    if (!current.offer || retry && (current.offer.result?.issue || current.offer.fault)) {
      current.attempt++;
      current.offer = begin(lookup(model, capacity(), current.controller.signal));
    }
    const job = current.offer;
    if (hold) await job.done;
    if (job.result) return { ...empty, attempt: current.attempt, offer: job.result };
    if (job.fault) return { ...empty, attempt: current.attempt, error: job.fault };
    soon();
    return { ...empty, progress: { stage: "Looking on Hugging Face" } };
  }
  if (missing(sources(revision)).length) {
    if (film) throw "Press Download on the Hugging Face card first.";
    if (pressed && !tooLarge(revision) && (!current.download || retry && current.download.fault)) {
      current.attempt++;
      current.progress = { stage: "Starting" };
      current.download = begin(download(current, revision, hold));
    }
    if (!current.download) return empty;
    if (hold) await current.download.done;
    if (current.download.fault) return { ...empty, attempt: current.attempt, error: current.download.fault };
    if (!hold) {
      soon();
      return { ...empty, progress: current.progress };
    }
  }
  current.download = undefined;
  if (listens(revision.task)) return listening(revision, sound ?? null, last.stream, film, fresh);
  const boxes = revision.task === "object-detection", match = revision.task === "zero-shot-image-classification";
  const disconnected = !image || match && !given?.length;
  if (last.pending && (disconnected || fresh || hold)) forget(last.pending);
  if (disconnected) return empty;
  const words = dense(given);
  const same = !fresh && image === last.asked && (!match || equalValues(words, last.askedWords));
  if (same && !last.pending && (!last.error || !hold)) return;
  const { width, height } = image;
  const request = () => {
    if (width * height > 32e6) throw "Resize this picture below 32 megapixels before running the model.";
    return infer({ pin: revision, picture: { width, height, data: pixelsAs(image, "rgba8") }, words: words ?? undefined }, revision.files[0].hash);
  };
  const asked = { asked: image, askedWords: words };
  if (hold) {
    try {
      return { ...empty, ...await request(), ...asked, picture: boxes ? image : null };
    } catch (error) {
      if (film) throw error;
      return { ...empty, ...asked, error: String(error) };
    }
  }
  let pending = fresh ? null : last.pending, made = fresh || last.error ? empty : {};
  const job = pending && jobs.get(pending);
  if (pending && job) {
    if (!job.result && !job.fault) {
      soon();
      return;
    }
    forget(pending);
    pending = null;
    if (job.fault) {
      if (same) return { ...empty, ...asked, error: job.fault };
      made = empty;
    } else {
      made = { ...job.result, picture: boxes ? last.asked : null, pending: null, progress: null };
      if (same) return made;
    }
  }
  pending ??= crypto.randomUUID();
  soon();
  if (!next(pending)) return { ...made, pending, progress: idle };
  const work = begin(request());
  busy = true;
  jobs.set(pending, work);
  work.done.then(() => {
    busy = false;
    setTimeout(forget, 5000, pending).unref();
  });
  return { ...made, ...asked, pending, progress: idle };
}
