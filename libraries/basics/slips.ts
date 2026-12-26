import { gp, instruments, type Tools } from "@gemma/core";

export const width = 236, tray = 122, bar = 30;
const row = 26, rows = 4, high = 21, gap = 5, size = 13;

export const words = (value: unknown) => typeof value === "number" ? String(Number(value.toPrecision(12))) : String(value);
export const line = (text: string) => text.replaceAll(/\s+/g, " ");

interface Slip { readonly words: string; readonly glue: boolean; readonly x: number; readonly y: number; readonly w: number }

function lay(parts: readonly string[], mark: string | undefined) {
  const glue = mark ? instruments.legible(mark).slice(0, 12) : "", wide = glue ? Math.min(60, 12 * instruments.measure(glue) + 8) : 0;
  const slips: Slip[] = [], room = width - 14;
  let x = 0, y = 0;
  for (const [i, part] of parts.entries()) {
    const shown = line(part.slice(0, 80)).replaceAll(/^ | $/g, "␣"), w = Math.min(room, Math.max(10, size * instruments.measure(shown) + 13)), tail = glue && i < parts.length - 1 ? wide : 0;
    if (x && x + w + tail > room) [x, y] = [0, y + 1];
    if (y === rows) return { slips, more: true };
    slips.push({ words: shown, glue: false, x: x + 7, y: 7 + y * row, w });
    if (tail) slips.push({ words: glue, glue: true, x: x + 7 + w, y: 7 + y * row, w: tail });
    x += w + tail + (mark === undefined ? gap : glue ? 0 : 1);
  }
  return { slips, more: false };
}

interface Tray { readonly mark?: string; readonly preview: boolean; readonly top?: number; readonly count?: number }
export function slips(p: Tools, parts: readonly string[], { mark, preview, top = 0, count = parts.length }: Tray) {
  const { slips, more } = lay(parts, mark), { ink, amber, low } = instruments, last = more && slips.pop();
  if (last) slips.push({ ...last, glue: false, words: "…" });
  p.opening(0, top, width, tray, { fill: "#2a3439" });
  for (const { words, glue, x, y, w } of slips) {
    p.draw.rect(x, top + y, w, high, { radius: glue ? 1 : 2.5, fill: glue ? amber : gp.linear("#fdfbf0", "#e6e0cc"), ...(!glue && { shadow: p.cast(1.2) }) });
    p.text(words, x + w / 2, top + y + 15.5, glue ? "#4a2c08" : ink, glue ? 12 : size, "middle", w - 6);
  }
  if (preview) p.veil({ y: top, height: tray, ground: "#2a3439" });
  p.lip(0, top, width, tray, { ends: 4 });
  if (!preview && count > 1) p.text(String(count), width - 9, top + tray - 7, low, 11, "end");
}
