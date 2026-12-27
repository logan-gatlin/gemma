import { canvas } from "@gemma/ui";

const width = 236, tray = 122, bar = 32, height = bar + 4 + tray, room = width - 14, high = 21;
export const words = (value: unknown) => typeof value !== "number" || Number.isInteger(value) ? String(value) : Number.isFinite(value) ? String(Number(value.toPrecision(15))) : "—";
const line = (text: string) => text.slice(0, 80).toWellFormed().replaceAll(/\r\n?|\n/g, "↵").replaceAll("\t", "⇥")
  .replaceAll(/^ +| +$/g, spaces => "␣".repeat(spaces.length)).replace(/^<svg/, "\u200b<svg");

export function slips(text: string | null | undefined, parts: readonly unknown[] | null | undefined, preview: boolean, mark?: string) {
  const joining = mark !== undefined, top = joining ? 0 : height - tray, y = joining ? height - bar : 0;
  const pieces = parts?.slice(0, 200).filter(part => part !== null).map(words), glue = mark && line(mark.slice(0, 12));
  const panel = canvas(width, height, p => {
    p.rect(0, y, width, bar, "glass");
    p.show(text == null ? null : line(text) || "“”", 10, y, width - 20, bar, { align: "start", size: 13, color: preview ? "faint" : "cable" });
    p.rect(0, top, width, tray, "glass");
    if (!pieces) return p.show(null, 0, top, width, tray);
    if (!pieces.length) return p.show("[ ]", 0, top, width, tray, { color: "quiet", size: 18 });
    const measure = (text: string, size: number) => p.show(text, 0, 0, undefined, high, { size, opacity: 0 }).box[2];
    const wide = glue ? Math.min(60, measure(glue, 12) + 6) : 0;
    let x = 0, row = 0;
    for (const [i, part] of pieces.entries()) {
      const shown = line(part), tail = i + 1 < pieces.length ? wide : 0, w = Math.min(room - tail, measure(shown, 13) + 11);
      if (row < 3 && x && x + w + tail > room) [x, row] = [0, row + 1];
      const more = row === 3 && x + w + tail > room - (i + 1 < pieces.length ? 22 : 0), y = top + 7 + row * 25;
      p.show(more ? "…" : shown, x + 7, y, more ? 17 : w, high, { size: 13, fill: ["#fffdf2", "#e6e0cc"], radius: 2.5, lift: 1 });
      if (more) break;
      if (tail) p.show(glue, x + w + 7, y, tail, high, { size: 12, color: "#4a2c08", fill: "#ffb45f", radius: 1 });
      x += w + tail + (joining ? wide ? 0 : 1 : 5);
    }
    if (preview) p.rect(3, top + 3, width - 6, tray - 6, { fill: "#13232594", radius: 4 });
    else if (parts && parts.length > 1) p.show(String(parts.length), 8, top + tray - 18, room, 14, { size: 11, align: "end", color: "quiet" });
  });
  const single = (y + bar / 2) / height, many = (top + tray / 2) / height;
  return joining ? panel.ports({ input: "parts", at: many }).ports({ output: "text", at: single })
    : panel.ports({ input: "text", at: single }).ports({ output: "parts", at: many });
}
