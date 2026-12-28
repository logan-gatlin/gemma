import type { Numbers, Size } from "@gemma/core";
import { flatten, resample, type Image } from "./matte-pixels.ts";

export interface Processor {
  readonly image_processor_type?: string; readonly feature_extractor_type?: string;
  readonly do_pad?: boolean; readonly pad_size?: number; readonly size_divisor?: number; readonly size_divisibility?: number;
  readonly ensure_multiple_of?: number; readonly keep_aspect_ratio?: boolean;
  readonly do_resize?: boolean; readonly size?: number | (Partial<Size> & { readonly shortest_edge?: number; readonly longest_edge?: number });
  readonly do_center_crop?: boolean; readonly crop_size?: Size | number; readonly crop_pct?: number;
  readonly resample?: number; readonly do_normalize?: boolean; readonly image_mean?: Numbers; readonly image_std?: Numbers;
  readonly do_rescale?: boolean; readonly rescale_factor?: number; readonly do_flip_channel_order?: boolean;
}

const unsupported = "Gemma can’t use these picture settings.";
const { floor, min, max } = Math;
const evenRound = (n: number) => n % 2 === 0.5 ? floor(n) : Math.round(n);
const square = (side: number) => ({ width: side, height: side });

function fit(image: Size, settings: Processor, patch: number) {
  const { size, do_resize, image_processor_type, feature_extractor_type, crop_pct, ensure_multiple_of: step = 1 } = settings;
  if (image_processor_type === "Swin2SRImageProcessor") return image;
  if (do_resize === false) return image;
  if (!do_resize || !size) throw unsupported;
  if (typeof size === "number") return square(size);
  const { shortest_edge: short, width, height } = size;
  if (width && height) {
    let x = width / image.width, y = height / image.height;
    if (settings.keep_aspect_ratio) x = y = Math.abs(x - 1) < Math.abs(y - 1) ? x : y;
    return { width: evenRound(image.width * x / step) * step, height: evenRound(image.height * y / step) * step };
  }
  if (!short) throw unsupported;
  if (size.longest_edge || settings.size_divisibility) {
    const small = min(image.width, image.height), large = max(image.width, image.height);
    const side = min(short, (size.longest_edge ?? Infinity) * small / large), unit = settings.size_divisibility ?? patch;
    const trim = (n: number) => floor(n / unit) * unit, a = trim(evenRound(side)), b = trim(side * large / small);
    return image.width < image.height ? { width: a, height: b } : { width: b, height: a };
  }
  const conv = (image_processor_type ?? feature_extractor_type)?.startsWith("ConvNext");
  if (conv && short >= 384) return square(short);
  const side = conv && crop_pct ? floor(short / crop_pct) : short;
  return image.width < image.height
    ? { width: side, height: floor(image.height * side / image.width) }
    : { width: floor(image.width * side / image.height), height: side };
}

function checked({ width, height }: Size) {
  if (![width, height].every(x => Number.isInteger(x) && x > 0 && x <= 8192) || width * height > 16e6) throw "The model needs too large a picture.";
}

export function prepare(image: Image, settings: Processor, patch = 1) {
  const resized = fit(image, settings, patch), { do_normalize, image_mean, image_std, do_rescale, rescale_factor, resample: filter } = settings;
  const crop = settings.do_center_crop ? settings.crop_size : settings.crop_pct && typeof settings.size === "object" ? settings.size.shortest_edge : resized;
  if (!crop || do_rescale && !Number.isFinite(rescale_factor) || do_normalize &&
    (!image_mean || !image_std || image_mean.length !== 3 || image_std.length !== 3 || !image_mean.every(Number.isFinite) || !image_std.every(n => n > 0))) throw unsupported;
  const target = typeof crop === "number" ? square(crop) : crop;
  const reflect = settings.image_processor_type === "Swin2SRImageProcessor";
  const pad = settings.do_pad ? settings.size_divisor ?? settings.pad_size : 0;
  if (pad && (!Number.isInteger(pad) || pad < 1)) throw unsupported;
  const padded = (n: number) => pad ? (reflect ? floor(n / pad) + 1 : Math.ceil(n / pad)) * pad : n;
  const width = padded(target.width), height = padded(target.height);
  const xPad = reflect ? 0 : floor((width - target.width) / 2), yPad = reflect ? 0 : floor((height - target.height) / 2);
  checked(resized);
  checked({ width, height });
  const { width: w, height: h } = resized, left = floor((w - target.width) / 2), top = floor((h - target.height) / 2), scale = do_rescale ? rescale_factor! : 1;
  if ((image.width !== w || image.height !== h) && filter !== 2 && filter !== 3) throw unsupported;
  const mirror = (n: number, size: number) => n < size ? n : min(n % (2 * size), 2 * size - 1 - n % (2 * size));
  const data = reflect ? image.data : flatten(image), plane = width * height, values = new Float32Array(3 * plane);
  for (let c = 0; c < 3; c++) {
    const offset = settings.do_flip_channel_order ? 2 - c : c;
    const channel = image.width === w && image.height === h ? null : resample({ ...image, data, step: 4, offset }, w, h, filter as 2 | 3);
    const mean = do_normalize ? Math.fround(image_mean![c]) : 0, spread = do_normalize ? Math.fround(image_std![c]) : 1;
    for (let y = 0; y < (reflect ? height : target.height); y++) for (let x = 0; x < (reflect ? width : target.width); x++) {
      const u = reflect ? mirror(x, w) : x + left, v = reflect ? mirror(y, h) : y + top, i = v * w + u;
      const value = min(u, v) < 0 || u >= w || v >= h ? 0 : channel ? channel[i] : data[4 * i + offset];
      values[c * plane + (y + yPad) * width + x + xPad] = Math.fround(Math.fround(value * scale) - mean) / spread;
    }
  }
  return { width, height, values, target, xPad, yPad };
}
