import { gp, instruments, mediaError, ui, type Face, type Picture, type Port } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { absent, widest } from "./matte.ts";
import { offer, work, workHeight, type Progress } from "./model-card.ts";
import type { Models } from "./matte-sources.ts";

const { picturePanel, travel } = instruments, wide = 266, small = { width: 64, height: workHeight }, gap = 7;
const about = { what: "Cuts out with BiRefNet and ViTMatte", by: "By ZhengPeng7 and HUST-VL", licence: "MIT and Apache 2.0" };

interface Card extends Face<object, { readonly image: Port<Picture>; readonly mask: Port<Picture>; readonly edgeWidth: Port<number> }> {
  readonly outputs: { readonly image: Picture | null; readonly mask: Picture | null }; readonly report: Progress | null;
}
const strands = [[10, -3, 50], [14, 2, 72], [18, -4, 58], [23, 3, 76], [27, -2, 46], [31, 4, 70], [36, -3, 62], [40, 4, 74], [44, 2, 44]];

function hair(from: number, y: number, bend: number, length: number, reach: number) {
  let path = `M${from - 2} ${y}`;
  for (let x = 0; x < Math.min(length, reach);) {
    x = Math.min(x + 6, length, reach);
    path += `L${from + x} ${y + bend * Math.sin(2.2 * x / length)}`;
  }
  return path;
}

const band = () => ui.number("edgeWidth", { width: wide, height: 54, inset: 160, sign(p, { value, color }) {
  const left = 5, right = 160, high = p.height - 10, edge = (left + right) / 2, reach = travel("edge", 72 * clamp(value / widest));
  p.draw.rect(left, 5, edge - left, high, { fill: gp.fade(color, 0.3) });
  if (reach) {
    p.path(strands.map(([y, bend, length]) => hair(edge, y, bend, length, reach)).join(""), gp.fade(color, 0.6), 1.5);
    p.draw.rect(edge - reach, 5, 2 * reach, high, { fill: gp.fade(instruments.amber, 0.25) });
  }
  for (const side of reach ? [-1, 1] : [1]) p.line(edge + side * reach, 6, edge + side * reach, 4 + high, color, 2);
} });

export function face(context: Card, models: Models) {
  const { ports, busy, error, outputs } = context, { image, mask: rough } = ports;
  const picture = outputs.image, edge = instruments.sample(context, "edgeWidth"), missing = !image.value || rough.connected && !rough.value || edge === null;
  const damaged = [image, rough].map(({ value }) => value && mediaError(value)).find(words => words);
  const ready = !missing && !damaged, running = ready && busy, idle = ready && !running && !picture;
  const files = ready && !picture && edge !== null ? absent(models, rough.connected, edge) : [], fault = damaged ?? (idle && error || undefined);
  const narrow = wide - (rough.connected ? 2 : 1) * (small.width + gap);
  return [
    ui.column([
      ui.ports(picturePanel(picture, { note: files.length ? "" : "—", fault, paint: p => { if (files.length) offer(p, about); } }), { input: "image", output: "image" }),
      ui.ports(ui.row([
        ...rough.connected ? [picturePanel(rough.value, { ...small, fault: null })] : [],
        work(context, { files, idle, running, done: !!picture, width: narrow }),
        picturePanel(outputs.mask, { ...small, fault: null }),
      ], { gap }), { input: "mask", output: "mask" }),
    ], { gap }),
    band(),
  ];
}
