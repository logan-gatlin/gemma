import { address, choice, input, node, number, setting, write } from "@gemma/core";
import { field, knob, plate, readout, row } from "@gemma/ui";
import { small } from "./midi.ts";
import { channelInput, destination, onChannel } from "./learn.ts";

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
  settings: { device: setting(address("midi:", { save: true }), ""), kind: setting(choice(...kinds), "Knob") },
  inputs: ({ kind }) => ({
    value: input(number({ min: kind === "Pitch bend" ? -1 : 0, max: 1, unit: "%" }), 0, "How far to turn it, from 0 to 1, or from -1 to 1 for pitch bend."),
    ...kind === "Knob" && { number: input(number({ min: 0, max: 127, step: 1 }), 1, "Which knob to turn, by its MIDI number.") },
    channel: channelInput,
  }),
  outputs: {},
  execute({ value, number: knob, channel, device, kind }, last) {
    const wire = device || null;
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
  display({ device, kind, number: id, channel }) {
    return plate(
      row(knob("value"), field("value", { label: "" }).width(123).height(43).fontSize(22)),
      field("kind", { label: "", names: short }),
      kind === "Knob" ? field("number") : readout(null, { fill: "idle", align: "center" }).ports({ input: "number" }),
      field("channel"), destination(device, part(kind, id, channel)),
    );
  },
});
