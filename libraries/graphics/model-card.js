import { instruments, ui } from "@gemma/core";
import { megabytes } from "./onnx-files.js";

const { amber, ivory, low, mint } = instruments;

export const workHeight = 48;

export function offer(p, { what, by, licence }) {
  [[what, mint, 14], [`${by}, ${licence}`, low, 12.5], ["Download once, then it works offline", low, 12.5]]
    .forEach(([line, color, size], i) => p.text(p.width / 2, p.height / 2 - 16 + 21 * i, line, color, size, "middle", p.width - 20));
}

function counted({ stage, done, total }) {
  if (stage === "Downloading") return `${Math.floor(done)} of ${Math.round(total)} MB`;
  return total ? `${done} of ${total}` : "";
}

const gauge = (width, state, done) => instruments.screen(workHeight, p => {
  const bar = width - 16, color = state ? amber : mint, share = instruments.travel("share", state ? Math.min(1, state.done / state.total || 0) : done ? 1 : 0);
  p.draw.text(8, 16, state ? state.stage : done ? "Done" : "", { color, size: 11.5, maxWidth: bar });
  p.draw.rect(8, 22, bar, 6, { fill: "#30464a", radius: 2 });
  if (share > 0) p.draw.rect(8, 22, Math.max(3, bar * share), 6, { fill: color, radius: 2 });
  if (state) p.draw.text(width - 8, 41, counted(state), { color: ivory, size: 11.5, align: "end", maxWidth: bar });
}, width);

export function work({ report, error }, { files, idle, running, done, width }) {
  if (!idle) return gauge(width, running && (report ?? { stage: "Starting" }), done);
  const label = error ? "Try again" : files.length ? `Download ${Math.round(megabytes(files))} MB` : "Start";
  return instruments.springKeys([[ui.again(), label]], { width, height: workHeight });
}
