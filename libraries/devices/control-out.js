import { choice, input, instruments, number, ui } from "@gemma/core";
import { chosen, onChannel, towards } from "./learn.js";

const channels = { min: 1, max: 16 }, knobs = { min: 0, max: 127 };
const kinds = ["Knob", "Pitch bend", "Key pressure"], short = ["Knob", "Bend", "Pressure"];
const part = (kind, knob, channel) => onChannel(kind === "Knob" ? `Knob ${Math.round(knob)}` : kind, Math.round(channel));

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3.6 13.8a6 6 0 1 1 8.2-.6M7.6 9.2 10 5.4M12 10.5h4.5m-2-2 2 2-2 2"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Control Out", description: "Turn a knob of a synthesizer or another program",
  tags: ["midi", "cc", "controller", "fader", "automation", "pitch bend", "aftertouch", "synth", "send", "output"],
  drives: true,
  config: { device: "", kind: "Knob" },
  validate: { device: value => typeof value === "string", kind: choice(...kinds) },
  inputs: {
    value: input(number(), 0, "How far to turn it, from 0 to 1, or from -1 to 1 for pitch bend."),
    number: input(number(), 1, "Which knob to turn, by its MIDI number."),
    channel: input(number(), 1, "The MIDI channel, from 1 to 16."),
  },
  when: { number: { kind: "Knob" } },
  outputs: {},
  execute({ inputs: { value, number: knob, channel }, config: { device, kind }, drive }) {
    if (!device || [value, knob, channel].includes(null)) return {};
    drive(towards(part(kind, knob, channel), device), value);
    return {};
  },
  display(context) {
    const { device, kind } = context.config, [knob, channel] = ["number", "channel"].map(key => instruments.sample(context, key));
    const min = kind === "Pitch bend" ? -1 : 0;
    return [
      ui.ports(instruments.encoder(context, "value", { min, max: 1, step: 0.02 }), { input: "value" }),
      ui.select("kind", { options: kinds, labels: short }),
      ui.number("number", { format: "integer", ...knobs }),
      ui.number("channel", { format: "integer", ...channels }),
      chosen(device, "midi", part(kind, knob, channel)),
    ];
  },
};
