let pen;

export function width(text, title) {
  pen ??= new OffscreenCanvas(1, 1).getContext("2d");
  pen.font = title ? "700 16px 'Noto Sans'" : "400 10.5px 'Adwaita Sans'";
  return Math.ceil(pen.measureText(text).width);
}
