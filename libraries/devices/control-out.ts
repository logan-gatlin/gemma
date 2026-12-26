import { choice, input, instruments, node, number, ui } from "@gemma/core";
import { channelField, channelInput, chosen, nearest, onChannel, towards } from "./learn.ts";

const knobs = { min: 0, max: 127 };
const kinds = ["Knob", "Pitch bend", "Key pressure"], short = ["Knob", "Bend", "Pressure"];
function part(kind: string, knob: number | null, channel: number | null) {
  if (kind !== "Knob") return onChannel(kind, channel);
  return knob === null ? null : onChannel(`Knob ${nearest(knob, knobs)}`, channel);
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3.6 13.8a6 6 0 1 1 8.2-.6M7.6 9.2 10 5.4M12 10.5h4.5m-2-2 2 2-2 2"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Control Out", description: "Turn a knob of a synthesizer or another program",
  tags: ["cc", "midi", "pitch bend", "controller", "fader", "aftertouch", "synth", "send", "automation", "output"],
  drives: true,
  config: { device: "", kind: "Knob" },
  validate: { kind: choice(...kinds) },
  inputs: {
    value: input(number(), 0, "How far to turn it, from 0 to 1, or from -1 to 1 for pitch bend."),
    number: input(number(), 1, "Which knob to turn, by its MIDI number."),
    channel: channelInput,
  },
  when: { number: ({ config }) => config.kind === "Knob" },
  outputs: {},
  execute({ inputs: { value, number: knob, channel }, config: { device, kind }, drive }) {
    const to = part(kind, knob, channel);
    if (device && to && value !== null) drive(towards(to, device), value);
    return {};
  },
  display(context) {
    const { device, kind } = context.config, { number: knob, channel } = instruments.samples(context, ["number", "channel"]);
    const min = kind === "Pitch bend" ? -1 : 0;
    return [
      ui.ports(instruments.encoder(context, "value", { min, max: 1, format: "percentage" }), { input: "value" }),
      ui.select("kind", { options: kinds, labels: short }),
      ui.number("number", { format: "integer", ...knobs }),
      channelField(),
      chosen(device, "midi", part(kind, knob, channel)),
    ];
  },
});
