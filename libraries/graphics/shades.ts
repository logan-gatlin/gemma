import type { Color, Vector3 } from "@gemma/core";

export interface Shade { readonly hue: number; readonly saturation: number; readonly brightness: number }

export function split([r, g, b]: Color): Shade {
  const brightness = Math.max(r, g, b), range = brightness - Math.min(r, g, b);
  if (!range) return { hue: 0, saturation: 0, brightness };
  const sector = brightness === r ? (g - b) / range : brightness === g ? 2 + (b - r) / range : 4 + (r - g) / range;
  return { hue: (sector + 6) % 6 / 6, saturation: range / brightness, brightness };
}

export function joined({ hue, saturation, brightness }: Shade): Vector3 {
  const turn = hue - Math.floor(hue);
  const channel = (offset: number) => {
    const k = (turn * 6 + offset) % 6;
    return brightness * (1 - saturation * Math.max(0, Math.min(1, k, 4 - k)));
  };
  return [channel(5), channel(3), channel(1)];
}

export function read(text: string): Color {
  const digits = text.trim().replace(/^#/, "");
  if (!/^([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(digits)) throw "Enter a color such as #F80 or #FF8800.";
  const size = digits.length < 6 ? 1 : 2, [r, g, b, a] = Array.from(digits.matchAll(RegExp(`.{${size}}`, "g")), ([part]) => parseInt(part.repeat(3 - size), 16) / 255);
  return a === undefined ? [r, g, b] : [r, g, b, a];
}
