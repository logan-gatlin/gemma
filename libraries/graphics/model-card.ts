import type { Remembered } from "@gemma/core";
import { again, busy, exporting, report, wish } from "@gemma/core/internal.ts";
import { canvas, travel, type Pen } from "@gemma/ui";
import { megabytes, type Part, type Report } from "./onnx-files.ts";

export interface About { readonly what: string; readonly by: string; readonly licence: string }
export interface Progress { readonly stage: string; readonly done?: number; readonly total?: number }

export type Tell = (progress: Progress | null) => void;
export interface Working extends Remembered { readonly progress?: Progress | null; readonly error?: string | null }

export const told: Tell = progress => report({ progress });

export interface Fetched { readonly name: string; failed?: unknown; missing(): readonly Part[]; open(report: Report): Promise<unknown> }

export async function ready(model: Fetched) {
  if (!model.missing().length) return true;
  if (exporting()) throw `${model.name} has to download its model first. Press Download on its card.`;
  if (!again()) {
    told(null);
    if (model.failed) throw model.failed;
    return false;
  }
  model.failed = undefined;
  told({ stage: "Starting" });
  try {
    return !!await model.open((stage, done, total) => told({ stage, ...total && { done, total } }));
  } catch (error) {
    throw model.failed = error;
  }
}

function act(p: Pen, width: number, foot: number, files: readonly Part[], { progress, error }: Working) {
  if (!busy()) return p.show(error ? "Try again" : files.length ? `Download ${Math.round(megabytes(files))} MB` : "Start", 8, foot, width - 16, 38, { fill: "key", onPress: {} });
  progressBar(p, width, foot, progress ?? { stage: "Starting" });
}

export function progressBar(p: Pen, width: number, foot: number, { stage, done = 0, total = 0 }: Progress) {
  const bar = width - 24, share = travel("share", total ? Math.min(1, done / total) : 0);
  p.show(stage, 12, foot - 2, bar, 19, { color: "hand", size: 13 });
  p.rect(12, foot + 20, bar, 5, { fill: "faint", radius: 2 });
  if (share) p.rect(12, foot + 20, bar * share, 5, { fill: "hand", radius: 2 });
  if (total) p.show(`${Math.floor(done)} / ${Math.round(total)}${stage === "Downloading" ? " MB" : ""}`, 12, foot + 26, bar, 16, { size: 11.5, align: "end" });
}

export function work(width: number, height: number, { what, by, licence }: About, files: readonly Part[], last: Working) {
  const running = busy(), { error } = last, foot = running && !files.length ? (height - 42) / 2 : height - 47;
  wish(200, 84, () => canvas(200, 84, p => {
    p.rect(0, 0, 200, 84, "glass");
    p.show(what, 8, 7, 184, 22, { color: "cable", size: 14 });
    act(p, 200, 37, files, last);
  }), !running || files.length > 0);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (error && !running) p.show(null, 5, 5, width - 10, foot - 8);
    else if (files.length) {
      const top = (foot - 65) / 2;
      p.show(what, 8, top, width - 16, 25, { color: "cable", size: 16 });
      p.show(by, 8, top + 27, width - 16, 19, { color: "quiet", size: 13 });
      p.show(licence, 8, top + 46, width - 16, 19, { color: "quiet", size: 13 });
    }
    act(p, width, foot, files, last);
  });
}
