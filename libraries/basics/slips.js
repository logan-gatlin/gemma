import { gp, instruments } from "@gemma/core";

export const width = 236, tray = 122, bar = 30;
const row = 26, rows = 4, high = 21, gap = 5, size = 13;

export const words = value => typeof value === "number" ? String(Number(value.toPrecision(12))) : String(value);
export const line = text => text.replaceAll(/\s+/g, " ");

const signs = { "\n": "↵", " ": "␣", "\t": "⇥" };
const sign = mark => mark.replaceAll(/[\n\t]|^ +| +$/g, blanks => signs[blanks[0]].repeat(blanks.length));

function lay(parts, mark) {
  const glue = mark ? sign(mark).slice(0, 12) : "", wide = glue ? Math.min(60, 12 * instruments.measure(glue) + 8) : 0;
  const slips = [], room = width - 14;
  let x = 0, y = 0;
  for (const [i, part] of parts.entries()) {
    const shown = line(part.slice(0, 80)).trim() || (part && "␣"), w = Math.min(room, Math.max(10, size * instruments.measure(shown) + 13)), tail = glue && i < parts.length - 1 ? wide : 0;
    if (x && x + w + tail > room) [x, y] = [0, y + 1];
    if (y === rows) return { slips, more: true };
    slips.push({ text: shown, x: x + 7, y: 7 + y * row, w });
    if (tail) slips.push({ glue, x: x + 7 + w, y: 7 + y * row, w: tail });
    x += w + tail + (mark === undefined ? gap : glue ? 0 : 1);
  }
  return { slips, more: false };
}

export function slips(p, parts, { mark, preview, top = 0, count = parts.length }) {
  const { slips, more } = lay(parts, mark), { ink, amber, low } = instruments;
  if (more) slips.splice(-1, 1, { ...slips.at(-1), glue: undefined, text: "…" });
  p.opening(0, top, width, tray, { fill: "#2a3439" });
  for (const { text, glue, x, y, w } of slips) {
    p.draw.rect(x, top + y, w, high, { radius: glue ? 1 : 2.5, fill: glue ? amber : gp.linear("#fdfbf0", "#e6e0cc"), ...(!glue && { shadow: p.cast(1.2) }) });
    p.text(x + w / 2, top + y + 15.5, glue ?? text, glue ? "#4a2c08" : ink, glue ? 12 : size, "middle", w - 6);
  }
  if (preview) p.veil({ y: top, height: tray, ground: "#2a3439" });
  p.lip(0, top, width, tray, { ends: 4 });
  if (!preview && count > 1) p.text(width - 9, top + tray - 7, String(count), low, 11, "end");
}
