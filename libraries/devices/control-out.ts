import { choice, input, instruments, node, number, ui, setting, string, write } from "@gemma/core";
import { midi, small } from "./midi.ts";
import { channelField, channelInput, chosen, onChannel } from "./learn.ts";

const kinds = ["Knob", "Pitch bend", "Key pressure"], short = ["Knob", "Bend", "Pressure"];
function part(kind: string, knob: number | null | undefined, channel: number | null) {
  if (kind !== "Knob") return onChannel(kind, channel);
  return knob == null ? null : onChannel(`Knob ${Math.floor(knob)}`, channel);
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3.6 13.8a6 6 0 1 1 8.2-.6M7.6 9.2 10 5.4M12 10.5h4.5m-2-2 2 2-2 2"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Control Out", description: "Turn a knob of a synthesizer or another program",
  tags: ["cc", "midi", "pitch bend", "controller", "fader", "aftertouch", "synth", "send", "automation", "output"],
  settings: { device: setting(string(), ""), kind: setting(choice(...kinds), "Knob") },
  inputs: ({ kind }) => ({
    value: input(number({ min: kind === "Pitch bend" ? -1 : 0, max: 1, unit: "%" }), 0, "How far to turn it, from 0 to 1, or from -1 to 1 for pitch bend."),
    ...kind === "Knob" && { number: input(number({ min: 0, max: 127, step: 1 }), 1, "Which knob to turn, by its MIDI number.") },
    channel: channelInput,
  }),
  outputs: {},
  execute({ value, number: knob, channel, device, kind }, last) {
    const wire = device ? midi(device) : null;
    if (last.wire && last.wire !== wire) write(last.wire, null);
    let message = null;
    if (channel !== null && value !== null) {
      const at = Math.floor(channel) - 1;
      if (kind === "Pitch bend") {
        const bend = 8192 + Math.round(value * (value > 0 ? 8191 : 8192));
        message = Uint8Array.of(224 + at, bend & 127, bend >> 7);
      } else if (kind === "Key pressure") message = Uint8Array.of(208 + at, small(value));
      else if (knob != null) message = Uint8Array.of(176 + at, Math.floor(knob), small(value));
    }
    if (wire) write(wire, message);
    return { wire };
  },
  display(context) {
    const { device, kind } = context.config, { number: knob, channel } = instruments.samples(context, ["number", "channel"]);
    return [
      ui.ports(instruments.encoder(context, "value"), { input: "value" }),
      ui.select("kind", { labels: short }),
      ui.number("number"),
      channelField(),
      chosen(device, "midi", part(kind, knob, channel)),
    ];
  },
});
