import { choice, input, number, setting } from "@gemma/core";

export const lines = { "Art-Net": { first: 0, last: 32767, port: 6454 }, sACN: { first: 1, last: 63999, port: 5568 } } as const;
export type Protocol = keyof typeof lines;
export const protocol = (start: Protocol, help?: string) => setting(choice("Art-Net", "sACN"), start, help);
export function universe(way: Protocol) {
  const { first: min, last: max } = lines[way];
  return input(number({ min, max, step: 1 }), min, `Which group of 512 channels, counted from ${min}.`);
}
