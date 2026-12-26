import { boolean, input, instruments, node, number, ui, type Port } from "@gemma/core";
import { channelField, channelInput, chosen, nearest, onChannel, towards, width } from "./learn.ts";

const pitches = { min: 0, max: 127 };
const notes = (channel: number | null) => onChannel("Notes", channel);

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.5 14V4.2l8-1.7v9.8"/><circle cx="4.4" cy="14" r="2.1"/><circle cx="12.4" cy="12.3" r="2.1"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Notes Out", description: "Play notes on a synthesizer or another program",
  tags: ["instrument", "midi", "piano", "synth", "keyboard", "pitch", "velocity", "chord", "output", "music", "drum", "send"],
  drives: true,
  config: { device: "" },
  inputs: {
    pitch: input(number(), 60, "The pitch of the note, where 60 is middle C."),
    velocity: input(number(), 0.8, "How hard the note is struck, from 0 to 1."),
    pressed: input(boolean(), false, "Plays the note while this is on."),
    channel: channelInput,
  },
  outputs: {},
  execute({ inputs: { pitch, velocity, pressed, channel }, config: { device }, drive }) {
    const to = notes(channel);
    if (device && to) drive(towards(to, device), pressed && pitch !== null && velocity !== null ? [[nearest(pitch, pitches), velocity]] : []);
    return {};
  },
  display({ config, ports: { pitch, pressed, channel } }) {
    const at = <T>(port: Port<T>, i: number) => port.all?.[i] ?? port.value, count = Math.max(1, pitch.all?.length ?? 0, pressed.all?.length ?? 0);
    const down = Array.from({ length: count }, (_, i) => at(pressed, i) ? at(pitch, i) : null).filter(n => n !== null).map(n => nearest(n, pitches));
    return [
      instruments.piano(width, new Set(down)),
      ui.number("pitch", { ...pitches, step: 1 }),
      ui.number("velocity", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.ports(instruments.springKeys([[ui.hold("pressed"), "Play", pressed.connected]], { width }), { input: "pressed" }),
      channelField(),
      chosen(config.device, "midi", notes(channel.value)),
    ];
  },
});
