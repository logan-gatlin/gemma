import { instruments } from "@gemma/core";

type Argument = string | number | boolean;
export const words = (value: unknown): string => Array.isArray(value) ? value.map(words).join("  ")
  : typeof value === "number" ? instruments.numberText(value, { digits: 6 }) : String(value);

function text(value: string) {
  const bytes = Buffer.from(value.replaceAll("\0", ""));
  return Buffer.concat([bytes, Buffer.alloc(4 - bytes.length % 4)]);
}

function argument(value: Argument): readonly [string, Buffer] {
  if (typeof value === "string") return ["s", text(value)];
  const bytes = Buffer.alloc(4);
  if (typeof value === "boolean") bytes.writeInt32BE(Number(value));
  else bytes.writeFloatBE(value);
  return [typeof value === "boolean" ? "i" : "f", bytes];
}

export function message(address: string, value: readonly (Argument | readonly (Argument | null)[] | null)[]) {
  const parts = value.flat().filter(part => part !== null).map(argument);
  return parts.length ? Buffer.concat([text(address), text("," + parts.map(([tag]) => tag).join("")), ...parts.map(([, bytes]) => bytes)]) : null;
}
