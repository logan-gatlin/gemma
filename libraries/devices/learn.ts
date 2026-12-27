import { gp, input, number } from "@gemma/core";
import { addressName, learnPress, sendLamp } from "@gemma/core/internal.ts";
import { canvas, field, row } from "@gemma/ui";

export const width = 212, tall = 34;

export function listen(binding: string, wish?: { readonly part?: string; readonly device?: string }, locked = false, wide = width) {
  const key = (armed: boolean) => canvas(wide, tall, p => p.show(armed ? "Listening…" : "Learn", 0, 0, wide, tall, {
    fill: armed ? "down" : "key", ...locked && { onPress: false },
  }));
  return gp.div().relative().size(wide, tall).children([key(false), key(true).absolute().inset(0).opacity(0).armed(look => look.opacity(1))])
    .onPress(!locked && learnPress(binding, wish));
}

export function binding(name: string) {
  const [part, device] = parted(name).map(word => word.replace(/^<svg/, "\u200b<svg"));
  return canvas(width, 50, p => {
    p.rect(0, 0, width, 50, "glass");
    p.show(part || null, 8, device ? 4 : 10, width - 16, device ? 23 : 30, { color: "cable", size: 15 });
    if (device) p.show(device, 8, 25, width - 16, 20, { color: "quiet", size: 12 });
  });
}

export function parted(control: string) {
  const at = control.indexOf(" on ");
  return at < 0 ? [control] : [control.slice(0, at), control.slice(at + 4)];
}

export function destination(device: string, part: string | null) {
  const lamp = device && part ? sendLamp(`${part} to ${addressName(device)}`) : null;
  return row(field("device", { label: "" }).width(width - (lamp ? 29 : 0)), lamp);
}

export const channelInput = input(number({ min: 1, max: 16, step: 1 }), 1, "The MIDI channel, from 1 to 16.");
export function onChannel(part: string, given: number | null) {
  if (given === null) return null;
  const channel = Math.floor(given);
  return channel === 1 ? part : `${part} (channel ${channel})`;
}
