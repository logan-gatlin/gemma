import { instruments, ui, type Remembered, type Tools } from "@gemma/core";
import { report } from "@gemma/core/internal.ts";
import { megabytes, type Part } from "./onnx-files.ts";

const { amber, ivory, low, mint } = instruments;

export interface About { readonly what: string; readonly by: string; readonly licence: string }
export interface Progress { readonly stage: string; readonly done?: number; readonly total?: number }

export type Tell = (progress: Progress | null) => void;
export interface Working extends Remembered { readonly progress?: Progress | null }

export const told: Tell = progress => report({ progress });
export const workHeight = 48;

export function offer(p: Tools, { what, by, licence }: About) {
  ([[what, mint, 14], [`${by}, ${licence}`, low, 12.5], ["Download once, then it works offline", low, 12.5]] as const)
    .forEach(([line, color, size], i) => p.text(line, p.width / 2, p.height / 2 - 16 + 21 * i, color, size, "middle", p.width - 20));
}

function counted({ stage, done = 0, total = 0 }: Progress) {
  if (stage === "Downloading") return `${Math.floor(done)} of ${Math.round(total)} MB`;
  return total ? `${done} of ${total}` : "";
}

const gauge = (width: number, state: Progress | null, done: boolean) => instruments.screen(workHeight, p => {
  const bar = width - 16, color = state ? amber : mint, share = instruments.travel("share", state ? Math.min(1, (state.done ?? 0) / (state.total ?? 0) || 0) : done ? 1 : 0);
  p.draw.text(state ? state.stage : done ? "Done" : "", 8, 16, { color, size: 11.5, maxWidth: bar });
  p.draw.rect(8, 22, bar, 6, { fill: "#30464a", radius: 2 });
  if (share > 0) p.draw.rect(8, 22, Math.max(3, bar * share), 6, { fill: color, radius: 2 });
  if (state) p.draw.text(counted(state), width - 8, 41, { color: ivory, size: 11.5, align: "end", maxWidth: bar });
}, width);

export function work({ progress = null }: Working, { error,  files, idle, running, done = false, width }: {
  readonly error: string | null; readonly files: readonly Part[]; readonly idle: boolean; readonly running: boolean; readonly done?: boolean; readonly width: number;
}) {
  if (!idle) return gauge(width, running ? progress ?? { stage: "Starting" } : null, done);
  const label = error ? "Try again" : files.length ? `Download ${Math.round(megabytes(files))} MB` : "Start";
  return instruments.springKeys([[ui.again(), label]], { width, height: workHeight });
}
