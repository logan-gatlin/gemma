const families = ["'Adwaita Sans'", "'Noto Sans'", "'Cascadia Mono'"];
let pen;

export function width(text, size, weight, family) {
  pen ??= new OffscreenCanvas(1, 1).getContext("2d");
  pen.font = `${weight} ${size}px ${families[family]}`;
  return pen.measureText(text).width;
}
