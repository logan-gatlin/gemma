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
  config: { device: "" },
  validate: { device: value => typeof value === "string" },
  inputs: { value: input(number(), 0), kind: input(choice(...kinds), "Knob"), knob: input(number(), 1), channel: input(number(), 1) },
  when: { knob: { kind: "Knob" } },
  labels: { inputs: { kind: "Control", knob: "Number" } },
  outputs: {},
  execute({ inputs: { value, kind, knob, channel }, config: { device }, drive }) {
    if (!device || [value, kind, knob, channel].includes(null)) return {};
    drive(towards(part(kind, knob, channel), device), value);
    return {};
  },
  display(context) {
    const [kind, knob, channel] = ["kind", "knob", "channel"].map(key => instruments.sample(context, key));
    const min = kind === "Pitch bend" ? -1 : 0;
    return [
      ui.ports(instruments.encoder(context, "value", { min, max: 1, step: 0.02 }), { input: "value" }),
      instruments.bank("kind", kinds, { labels: short }),
      ui.number("knob", { format: "integer", ...knobs }),
      ui.number("channel", { format: "integer", ...channels }),
      chosen(context.config.device, "midi", part(kind, knob, channel)),
    ];
  },
};
