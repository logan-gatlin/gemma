const families = ["'Adwaita Sans'", "'Noto Sans'", "'Cascadia Mono'"];
let pen: OffscreenCanvasRenderingContext2D;

export function width(text: string, size: number, weight: number, family: number) {
  pen ??= new OffscreenCanvas(1, 1).getContext("2d")!;
  pen.font = `${weight} ${size}px ${families[family]}`;
  return pen.measureText(text).width;
}
