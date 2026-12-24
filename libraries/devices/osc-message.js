import { instruments } from "@gemma/core";

export const words = value => Array.isArray(value) ? value.map(words).join("  ")
  : typeof value === "number" ? instruments.formatNumber("default", value).text : String(value);

function text(value) {
  const bytes = Buffer.from(value.replaceAll("\0", ""));
  return Buffer.concat([bytes, Buffer.alloc(4 - bytes.length % 4)]);
}

function argument(value) {
  if (typeof value === "string") return ["s", text(value)];
  const bytes = Buffer.alloc(4);
  if (typeof value === "boolean") bytes.writeInt32BE(Number(value));
  else bytes.writeFloatBE(value);
  return [typeof value === "boolean" ? "i" : "f", bytes];
}

export function message(address, value) {
  const parts = [value].flat(Infinity).filter(part => part !== null).map(argument);
  return parts.length ? Buffer.concat([text(address), text("," + parts.map(([tag]) => tag).join("")), ...parts.map(([, bytes]) => bytes)]) : null;
}
