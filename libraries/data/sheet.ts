import { gp, type Edit, type Vector4 } from "@gemma/core";

interface Style { readonly title?: string; readonly size?: number; readonly side?: "Right" | "Center"; readonly wrong?: boolean }

export function cell(binding: string, [x, y, w, h]: Vector4, text: string, edit: Edit, { title, size = 14, side, wrong = !!text && !!title && text !== title }: Style) {
  const color = wrong ? "#b04e00" : title && !text ? "#7b8584" : "#292e32";
  if (title) size = Math.max(11, Math.min(size, (w - 8) / (0.57 * title.length)));
  return gp.text(text || title || "").absolute().left(x).top(y).size(w, h).rounded(3).paddingX(title ? 4 : 6).fontSize(size).color(color).truncate()
    .style({ ...wrong && { bg: "#ffb25b40" }, text: { line_height: h + "px", ...side && { text_align: side } } })
    .hover(look => look.bg("#292e3212")).edit(binding, { ...edit, text, ...edit.format && { words: true } });
}
