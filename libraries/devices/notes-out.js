import { boolean, input, instruments, number, ui } from "@gemma/core";
import { chosen, onChannel, towards, width } from "./learn.js";

const channels = { min: 1, max: 16 };
const notes = channel => onChannel("Notes", Math.round(channel));

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.5 14V4.2l8-1.7v9.8"/><circle cx="4.4" cy="14" r="2.1"/><circle cx="12.4" cy="12.3" r="2.1"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Notes Out", description: "Play notes on a synthesizer or another program",
  tags: ["midi", "piano", "synth", "keyboard", "pitch", "velocity", "chord", "music", "drum", "instrument", "send", "output"],
  drives: true,
  config: { device: "" },
  validate: { device: value => typeof value === "string" },
  inputs: {
    pitch: input(number(), 60, "The pitch of the note, where 60 is middle C."),
    velocity: input(number(), 0.8, "How hard the note is struck, from 0 to 1."),
    pressed: input(boolean(), false, "Plays the note while this is on."),
    channel: input(number(), 1, "The MIDI channel, from 1 to 16."),
  },
  outputs: {},
  all: ["pitch", "pressed"],
  execute({ inputs: { pitch, velocity, pressed, channel }, config: { device }, drive }) {
    if (device && channel !== null)
      drive(towards(notes(channel), device), pressed && pitch !== null && velocity !== null ? [[pitch, velocity]] : []);
    return {};
  },
  display({ config, ports: { pitch, pressed, channel } }) {
    const at = (port, i) => port.all?.[i] ?? port.value, count = Math.max(1, pitch.all?.length ?? 0, pressed.all?.length ?? 0);
    const down = Array.from({ length: count }, (_, i) => i).filter(i => at(pressed, i)).map(i => Math.round(at(pitch, i)));
    return [
      instruments.piano(width, new Set(down)),
      ui.number("pitch", { min: 0, max: 127, step: 1 }),
      ui.number("velocity", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.ports(instruments.springKeys([[ui.hold("pressed"), "Play", pressed.connected]], { width }), { input: "pressed" }),
      ui.number("channel", { format: "integer", ...channels }),
      chosen(config.device, "midi", notes(channel.value)),
    ];
  },
};
