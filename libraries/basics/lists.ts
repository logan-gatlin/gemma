import { gp, type Kind } from "@gemma/core";
import { color, isRecord, isShade, kindsOf } from "@gemma/core/internal.ts";
import type { Pen } from "@gemma/ui";

export const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];

export const example = [3, 1, 2];

export const chipWidth = (kind: Kind, value: unknown) => kindsOf(kind).some(k => k.name === "color" || k.type === "texture") || typeof value === "number" || typeof value === "boolean" ? 34 : 52;

export function chip(p: Pen, value: unknown, x: number, y: number, width: number, height: number, type?: Kind, opacity = 1) {
  if ((type?.fields || !type || type.type === "any") && isRecord(value)) {
    const record = value, keys = Object.keys(type?.fields ?? {});
    const name = keys.find(key => typeof record[key] === "string") ?? keys[0] ?? Object.keys(record)[0];
    if (name) {
      const part = record[name];
      value = typeof part === "number" ? name + " " + part : part;
      type = type?.fields?.[name];
    }
  }
  if ((!type || type.type === "any") && isShade(value)) type = color();
  const left = x - width / 2, top = y - height / 2;
  if (value == null) return p.show(null, left, top, width, height, { stroke: "#91a0a4", radius: 3, opacity });
  p.rect(left, top, width, height, { fill: ["#fffef9", "#efede4"], radius: 3, lift: height > 30 ? 3 : 1, opacity });
  const ink = type && kindsOf(type).some(k => k.type === "sound") ? "bright" : undefined;
  p.show(value, left + 2, top + 2, width - 4, height - 4, { size: height * 0.5, color: ink, opacity, type: Array.isArray(value) ? type : undefined });
}

export const cordColors = jackets.map(color => gp.blend(color, "#ffffff", 0.18));

export function cord(a: number, b: number, from: number, to: number) {
  const middle = (from + to) / 2, [start, end] = [a, b].map(x => x.toFixed(2));
  return `M${start} ${from}C${start} ${middle + 4} ${end} ${middle - 4} ${end} ${to}`;
}
